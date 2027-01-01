//! The companion app: a small web server, so that a phone's browser can put figures on
//! the portal.
//!
//! Everyone on the network can reach it, so it only runs while the user wants it, and
//! every request needs the key from the QR code. Only the page itself is free to read:
//! it's the same for everyone, and part of an app that anyone can download.

use std::{
    io::{self, Read, Write},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::Duration,
};

use serde::Serialize;

use crate::{lock, qr};

/// Phones on a home network, with room for pictures loading side by side.
const MAX_CONNECTIONS: usize = 48;
const MAX_HEAD: usize = 16 * 1024;
const MAX_BODY: usize = 64 * 1024;
/// A phone that stops halfway through a request doesn't keep its thread.
const TIMEOUT: Duration = Duration::from_secs(10);
/// How often to write to a quiet phone, which is how one that left is noticed.
const HEARTBEAT: Duration = Duration::from_secs(15);

pub struct Request {
    pub method: String,
    /// Without the part after the question mark.
    pub path: String,
    pub body: Vec<u8>,
}

pub struct Response {
    status: u16,
    kind: String,
    body: Vec<u8>,
    /// Whether the phone may keep it for a while.
    keeps: bool,
}

impl Response {
    pub fn json(value: &impl Serialize) -> Self {
        let body = serde_json::to_vec(value).unwrap_or_default();
        Self::new(200, "application/json", body)
    }

    /// A message written for the user, as every command's error is.
    pub fn error(status: u16, message: &str) -> Self {
        let body = serde_json::json!({ "error": message }).to_string();
        Self::new(status, "application/json", body.into())
    }

    /// A file of this kind, such as `image/png`. `keeps` says whether the phone may keep
    /// it for a while, which suits files whose address changes when they do.
    pub fn file(kind: &str, body: Vec<u8>, keeps: bool) -> Self {
        Self {
            keeps,
            ..Self::new(200, kind, body)
        }
    }

    pub fn not_found() -> Self {
        Self::error(404, "That's not here.")
    }

    fn new(status: u16, kind: &str, body: Vec<u8>) -> Self {
        Self {
            status,
            kind: kind.into(),
            body,
            keeps: false,
        }
    }

    fn send(&self, stream: &mut TcpStream) -> io::Result<()> {
        let reason = match self.status {
            200 => "OK",
            403 => "Forbidden",
            404 => "Not Found",
            _ => "Error",
        };
        let caching = if self.keeps {
            "private, max-age=86400, immutable"
        } else {
            "no-store"
        };
        write!(
            stream,
            "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\n\
             Cache-Control: {caching}\r\n{COMMON_HEADERS}\r\n",
            self.status,
            self.kind,
            self.body.len(),
        )?;
        stream.write_all(&self.body)
    }
}

/// The key is in the page's address, so that never goes to another site, and the page
/// only loads what Skylauncher itself serves.
const COMMON_HEADERS: &str = "Connection: close\r\nX-Content-Type-Options: nosniff\r\n\
     Referrer-Policy: no-referrer\r\n\
     Content-Security-Policy: default-src 'self'; style-src 'self' 'unsafe-inline'; \
     img-src 'self' data: blob:\r\n";

/// What the app shows about the companion while it's on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanionStatus {
    /// The address for the phone, with the key.
    url: String,
    /// That address as a QR code, row by row. `true` is dark.
    code: Vec<Vec<bool>>,
    /// How many phones are showing the page now.
    phones: usize,
}

type Files = dyn Fn(&str) -> Option<Response> + Send + Sync;
type Handler = dyn Fn(&Request) -> Response + Send + Sync;
type Notify = dyn Fn(usize) + Send + Sync;

struct Shared {
    key: String,
    stopped: AtomicBool,
    connections: AtomicUsize,
    /// Where to send news for each phone that's showing the page.
    phones: Mutex<Vec<(u64, Sender<String>)>>,
    next_phone: AtomicU64,
    files: Box<Files>,
    handler: Box<Handler>,
    /// Told how many phones there are whenever that changes.
    notify: Box<Notify>,
}

struct Running {
    address: SocketAddr,
    url: String,
    code: Vec<Vec<bool>>,
    shared: Arc<Shared>,
}

#[derive(Default)]
pub struct Companion(Mutex<Option<Running>>);

impl Companion {
    pub fn status(&self) -> Option<CompanionStatus> {
        lock(&self.0).as_ref().map(|running| CompanionStatus {
            url: running.url.clone(),
            code: running.code.clone(),
            phones: lock(&running.shared.phones).len(),
        })
    }

    /// Starts answering phones on `host`, with a new key. Does nothing if it's on already.
    ///
    /// `files` gives the page and what it's made of, by path, to anyone who asks.
    /// `handler` answers everything else, for those with the key, and `GET /api/state`
    /// must give what `publish` sends. `notify` gets the number of phones when it changes.
    pub fn start(
        &self,
        host: IpAddr,
        files: impl Fn(&str) -> Option<Response> + Send + Sync + 'static,
        handler: impl Fn(&Request) -> Response + Send + Sync + 'static,
        notify: impl Fn(usize) + Send + Sync + 'static,
    ) -> Result<(), String> {
        let mut running = lock(&self.0);
        if running.is_some() {
            return Ok(());
        }
        let failed = |error: io::Error| format!("The companion app couldn't be started: {error}");
        let listener = TcpListener::bind((host, 0)).map_err(failed)?;
        let address = listener.local_addr().map_err(failed)?;
        let mut key = [0; 16];
        getrandom::fill(&mut key)
            .map_err(|error| format!("The companion app couldn't be started: {error}"))?;
        let key: String = key.iter().map(|byte| format!("{byte:02x}")).collect();
        let url = format!("http://{address}/?k={key}");
        let code = qr::encode(&url).ok_or("The companion app's address is too long.")?;
        let shared = Arc::new(Shared {
            key,
            stopped: AtomicBool::new(false),
            connections: AtomicUsize::new(0),
            phones: Mutex::default(),
            next_phone: AtomicU64::new(0),
            files: Box::new(files),
            handler: Box::new(handler),
            notify: Box::new(notify),
        });
        let accepting = shared.clone();
        thread::spawn(move || accept(&listener, &accepting));
        *running = Some(Running {
            address,
            url,
            code,
            shared,
        });
        Ok(())
    }

    /// Stops answering. The key stops working, so phones have to scan the next code.
    pub fn stop(&self) {
        let Some(running) = lock(&self.0).take() else {
            return;
        };
        running.shared.stopped.store(true, Ordering::SeqCst);
        // Each phone's thread ends when there's nobody left to send it news.
        lock(&running.shared.phones).clear();
        // Wakes the thread that waits for the next phone.
        let _ = TcpStream::connect_timeout(&running.address, Duration::from_secs(1));
    }

    /// Sends the portal's state to every phone that's showing the page.
    pub fn publish(&self, state: &impl Serialize) {
        let Some(shared) = lock(&self.0).as_ref().map(|running| running.shared.clone()) else {
            return;
        };
        let Ok(state) = serde_json::to_string(state) else {
            return;
        };
        send_all(&shared, &format!("data: {state}\n\n"));
    }

    /// Tells every phone that's showing the page that something else has changed, such as
    /// `figures`. It's for the phone to ask what.
    pub fn announce(&self, event: &str) {
        if let Some(running) = lock(&self.0).as_ref() {
            // An event without data isn't one.
            send_all(
                &running.shared,
                &format!("event: {event}\ndata: changed\n\n"),
            );
        }
    }
}

/// The address that other devices on the network know this computer by.
///
/// Asks the system which of its addresses it would reach the internet from. Nothing is
/// sent: a UDP socket only connects in name.
pub fn network_address() -> Result<IpAddr, String> {
    let missing = "This PC isn't on a network that a phone could reach it over.";
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|_| missing)?;
    socket
        .connect((Ipv4Addr::new(192, 0, 2, 1), 9))
        .map_err(|_| missing)?;
    let address = socket.local_addr().map_err(|_| missing)?.ip();
    if address.is_loopback() || address.is_unspecified() {
        return Err(missing.into());
    }
    Ok(address)
}

/// Sends a server-sent event to every phone.
fn send_all(shared: &Shared, event: &str) {
    for (_, phone) in &*lock(&shared.phones) {
        let _ = phone.send(event.to_owned());
    }
}

fn accept(listener: &TcpListener, shared: &Arc<Shared>) {
    for stream in listener.incoming() {
        if shared.stopped.load(Ordering::SeqCst) {
            return;
        }
        let Ok(stream) = stream else {
            continue;
        };
        if shared.connections.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            shared.connections.fetch_sub(1, Ordering::SeqCst);
            continue;
        }
        let shared = shared.clone();
        thread::spawn(move || {
            let _ = serve(&shared, stream);
            shared.connections.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

fn serve(shared: &Arc<Shared>, mut stream: TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let Some((request, query)) = read_request(&mut stream)? else {
        return Response::error(400, "That request can't be read.").send(&mut stream);
    };
    if request.method == "GET"
        && let Some(file) = (shared.files)(&request.path)
    {
        return file.send(&mut stream);
    }
    let key = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("k="))
        .unwrap_or("");
    if !same(key, &shared.key) {
        return Response::error(403, "Scan the code in Skylauncher again.").send(&mut stream);
    }
    if request.method == "GET" && request.path == "/api/events" {
        return send_news(shared, stream);
    }
    (shared.handler)(&request).send(&mut stream)
}

/// Compares all of both, so that the time it takes says nothing about the key.
fn same(given: &str, key: &str) -> bool {
    given.len() == key.len()
        && given
            .bytes()
            .zip(key.bytes())
            .fold(0, |different, (a, b)| different | (a ^ b))
            == 0
}

/// The request, and what's after the question mark in its address. `None` if it isn't
/// one that a browser would send here.
fn read_request(stream: &mut TcpStream) -> io::Result<Option<(Request, String)>> {
    let mut read = Vec::new();
    let mut buffer = [0; 2048];
    let head_end = loop {
        if let Some(end) = read.windows(4).position(|bytes| bytes == b"\r\n\r\n") {
            break end;
        }
        let count = stream.read(&mut buffer)?;
        if count == 0 || read.len() + count > MAX_HEAD {
            return Ok(None);
        }
        read.extend(&buffer[..count]);
    };
    let Ok(head) = std::str::from_utf8(&read[..head_end]) else {
        return Ok(None);
    };
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (Some(method), Some(target), Some(_)) = (first.next(), first.next(), first.next()) else {
        return Ok(None);
    };
    let length = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .map_or(Some(0), |(_, value)| value.trim().parse::<usize>().ok());
    let Some(length) = length.filter(|length| *length <= MAX_BODY) else {
        return Ok(None);
    };
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let request = Request {
        method: method.into(),
        path: path.into(),
        body: Vec::new(),
    };
    let query = query.to_owned();

    let mut body = read.split_off(head_end + 4);
    body.truncate(length);
    let already = body.len();
    body.resize(length, 0);
    stream.read_exact(&mut body[already..])?;
    Ok(Some((Request { body, ..request }, query)))
}

/// Keeps the connection open and sends the portal's state whenever it changes, as
/// server-sent events.
fn send_news(shared: &Arc<Shared>, mut stream: TcpStream) -> io::Result<()> {
    let (sender, news) = mpsc::channel();
    let id = shared.next_phone.fetch_add(1, Ordering::SeqCst);
    let count = {
        let mut phones = lock(&shared.phones);
        phones.push((id, sender));
        phones.len()
    };
    (shared.notify)(count);

    let result = (|| {
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\n\
             {COMMON_HEADERS}\r\n"
        )?;
        // It joined the list first, so no change is missed in between.
        let state = (shared.handler)(&Request {
            method: "GET".into(),
            path: "/api/state".into(),
            body: Vec::new(),
        });
        let mut event = [b"data: ", &state.body[..], b"\n\n"].concat();
        loop {
            stream.write_all(&event)?;
            stream.flush()?;
            event = loop {
                match news.recv_timeout(HEARTBEAT) {
                    Ok(event) => break event.into_bytes(),
                    Err(RecvTimeoutError::Timeout) => stream.write_all(b": still here\n\n")?,
                    // The companion was turned off.
                    Err(RecvTimeoutError::Disconnected) => return Ok(()),
                }
            };
        }
    })();

    let count = {
        let mut phones = lock(&shared.phones);
        phones.retain(|(phone, _)| *phone != id);
        phones.len()
    };
    if !shared.stopped.load(Ordering::SeqCst) {
        (shared.notify)(count);
    }
    result
}

#[cfg(test)]
mod tests;
