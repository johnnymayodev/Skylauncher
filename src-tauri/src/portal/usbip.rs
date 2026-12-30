//! Offers the portal over USB/IP, which the driver uses to plug it into Windows.
//!
//! See https://docs.kernel.org/usb/usbip_protocol.html. All numbers are big-endian.

use std::{
    collections::VecDeque,
    io::{self, Read, Write},
    net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use super::{SharedPortal, usb};
use crate::lock;

pub const BUS_ID: &str = "1-1";

const VERSION: u16 = 0x0111;
const LIST_REQUEST: u16 = 0x8005;
const LIST_REPLY: u16 = 0x0005;
const IMPORT_REQUEST: u16 = 0x8003;
const IMPORT_REPLY: u16 = 0x0003;

const SUBMIT: u32 = 1;
const UNLINK: u32 = 2;
const SUBMIT_REPLY: u32 = 3;
const UNLINK_REPLY: u32 = 4;
const HEADER_SIZE: usize = 48;
/// Far more than a full-speed device ever transfers at once.
const MAX_TRANSFER: usize = 64 * 1024;

const STALLED: i32 = -32;
const CANCELLED: i32 = -104;

/// How often a real portal can be read.
const REPORT_INTERVAL: Duration = Duration::from_millis(1);
/// How long a program may take to ask for the portal, or to accept data from it.
const PATIENCE: Duration = Duration::from_secs(5);
/// How often a waiting connection checks whether it was shut down.
const CLOSED_CHECK_INTERVAL: Duration = Duration::from_millis(100);

/// Listens until it's dropped.
pub struct Server {
    address: SocketAddr,
    stopping: Arc<AtomicBool>,
    attached: Arc<Mutex<Option<TcpStream>>>,
}

impl Server {
    /// Starts listening on a free port, for programs on this computer only.
    pub fn start(portal: Arc<SharedPortal>) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let server = Self {
            address: listener.local_addr()?,
            stopping: Arc::default(),
            attached: Arc::default(),
        };
        let stopping = server.stopping.clone();
        let attached = server.attached.clone();
        thread::Builder::new()
            .name("portal server".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    if stopping.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(stream) = stream else { continue };
                    let portal = portal.clone();
                    let attached = attached.clone();
                    let stopping = stopping.clone();
                    let _ = thread::Builder::new()
                        .name("portal connection".into())
                        // An error only means that the other side hung up.
                        .spawn(move || serve(stream, &portal, &attached, &stopping));
                }
            })?;
        Ok(server)
    }

    pub fn port(&self) -> u16 {
        self.address.port()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::SeqCst);
        if let Some(stream) = &*lock(&self.attached) {
            let _ = stream.shutdown(Shutdown::Both);
        }
        // Wakes the listener so that it sees it should stop.
        let _ = TcpStream::connect(self.address);
        // The portal must be free before it can be plugged in again.
        let deadline = Instant::now() + PATIENCE;
        while lock(&self.attached).is_some() && Instant::now() < deadline {
            thread::sleep(REPORT_INTERVAL);
        }
    }
}

fn serve(
    mut stream: TcpStream,
    portal: &SharedPortal,
    attached: &Mutex<Option<TcpStream>>,
    stopping: &AtomicBool,
) -> io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;

    let mut request = [0; 8];
    stream.read_exact(&mut request)?;
    match u16::from_be_bytes([request[2], request[3]]) {
        LIST_REQUEST => {
            let mut reply = operation(LIST_REPLY, true);
            reply.extend(1u32.to_be_bytes());
            reply.extend(device_record());
            reply.extend([3, 0, 0, 0]); // The one interface: HID.
            stream.write_all(&reply)
        }
        IMPORT_REQUEST => {
            let mut bus_id = [0; 32];
            stream.read_exact(&mut bus_id)?;
            let wanted = bus_id.split(|&byte| byte == 0).next();
            let accepted = wanted == Some(BUS_ID.as_bytes()) && {
                let mut attached = lock(attached);
                let is_free = attached.is_none() && !stopping.load(Ordering::SeqCst);
                if is_free {
                    *attached = Some(stream.try_clone()?);
                }
                is_free
            };
            if !accepted {
                return stream.write_all(&operation(IMPORT_REPLY, false));
            }
            portal.set_attached(true);
            let result = run_device(stream, portal);
            portal.set_attached(false);
            *lock(attached) = None;
            result
        }
        _ => Ok(()),
    }
}

fn operation(code: u16, succeeded: bool) -> Vec<u8> {
    let mut reply = Vec::new();
    reply.extend(VERSION.to_be_bytes());
    reply.extend(code.to_be_bytes());
    reply.extend(u32::from(!succeeded).to_be_bytes());
    reply
}

fn device_record() -> [u8; 312] {
    let mut record = [0; 312];
    let path = b"/skylauncher/portal";
    record[..path.len()].copy_from_slice(path);
    record[256..][..BUS_ID.len()].copy_from_slice(BUS_ID.as_bytes());
    // Bus 1, device 1, full speed.
    for (at, value) in [(288, 1u32), (292, 1), (296, 2)] {
        record[at..][..4].copy_from_slice(&value.to_be_bytes());
    }
    for (at, value) in [(300, usb::VENDOR_ID), (302, usb::PRODUCT_ID), (304, 0x0100)] {
        record[at..][..2].copy_from_slice(&value.to_be_bytes());
    }
    // Configuration 1 of 1, with one interface.
    record[309..].copy_from_slice(&[1, 1, 1]);
    record
}

struct PendingRead {
    sequence: u32,
    length: usize,
}

/// The sending side of an attached connection. A cancelled read must never be answered
/// after its cancellation, so the waiting reads share one lock with the stream.
struct Link {
    stream: TcpStream,
    reads: VecDeque<PendingRead>,
    closed: bool,
}

impl Link {
    fn finish(&mut self, sequence: u32, result: Result<usize, i32>, data: &[u8]) -> io::Result<()> {
        let (status, length) = match result {
            Ok(length) => (0, length),
            Err(status) => (status, 0),
        };
        let mut reply = header(SUBMIT_REPLY, sequence, status);
        reply[24..28].copy_from_slice(&(length as u32).to_be_bytes());
        // One write, so the header and data travel together.
        self.stream.write_all(&[&reply, data].concat())
    }

    fn send_data(&mut self, sequence: u32, data: &[u8]) -> io::Result<()> {
        self.finish(sequence, Ok(data.len()), data)
    }
}

fn header(command: u32, sequence: u32, status: i32) -> [u8; HEADER_SIZE] {
    let mut header = [0; HEADER_SIZE];
    header[..4].copy_from_slice(&command.to_be_bytes());
    header[4..8].copy_from_slice(&sequence.to_be_bytes());
    header[20..24].copy_from_slice(&status.to_be_bytes());
    header
}

fn run_device(mut stream: TcpStream, portal: &SharedPortal) -> io::Result<()> {
    stream.write_all(&[&operation(IMPORT_REPLY, true)[..], &device_record()].concat())?;
    stream.set_read_timeout(Some(CLOSED_CHECK_INTERVAL))?;
    let link = Mutex::new(Link {
        stream: stream.try_clone()?,
        reads: VecDeque::new(),
        closed: false,
    });
    let read_waiting = Condvar::new();

    thread::scope(|scope| {
        scope.spawn(|| {
            if answer_reads(&link, &read_waiting, portal).is_err() {
                // Also ends the loop below, which is waiting for data.
                let _ = lock(&link).stream.shutdown(Shutdown::Both);
            }
        });
        let result = loop {
            if let Err(error) = handle_request(&mut stream, &link, &read_waiting, portal) {
                break Err(error);
            }
        };
        lock(&link).closed = true;
        read_waiting.notify_one();
        result
    })
}

/// Answers the game's reads one by one, no faster than a real portal could.
fn answer_reads(
    link: &Mutex<Link>,
    read_waiting: &Condvar,
    portal: &SharedPortal,
) -> io::Result<()> {
    loop {
        let waiting = read_waiting
            .wait_while(lock(link), |link| link.reads.is_empty() && !link.closed)
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if waiting.closed {
            return Ok(());
        }
        drop(waiting);
        thread::sleep(REPORT_INTERVAL);

        let mut link = lock(link);
        // The read may have been cancelled in the meantime.
        if let Some(read) = link.reads.pop_front() {
            let report = portal.lock().next_report();
            link.send_data(read.sequence, &report[..read.length.min(report.len())])?;
        }
    }
}

/// Fills `buffer`, however long that takes: the driver may be quiet for as long as no game
/// is running.
///
/// On Windows, shutting down a connection doesn't wake a read that is already waiting. So
/// the wait is cut into short ones, and the next one fails. Only looking ahead is cut
/// short, because data can get lost when a real read is.
fn read(stream: &mut TcpStream, mut buffer: &mut [u8]) -> io::Result<()> {
    while !buffer.is_empty() {
        match stream.peek(&mut [0]) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(_) => {
                let length = stream.read(buffer)?;
                buffer = &mut buffer[length..];
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::TimedOut
                        | io::ErrorKind::WouldBlock
                        | io::ErrorKind::Interrupted
                ) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn handle_request(
    stream: &mut TcpStream,
    link: &Mutex<Link>,
    read_waiting: &Condvar,
    portal: &SharedPortal,
) -> io::Result<()> {
    let mut request = [0; HEADER_SIZE];
    read(stream, &mut request)?;
    let field = |at: usize| u32::from_be_bytes(request[at..at + 4].try_into().unwrap());
    let sequence = field(4);
    match field(0) {
        SUBMIT => {}
        UNLINK => {
            let cancelled = field(20);
            let mut link = lock(link);
            let position = link.reads.iter().position(|r| r.sequence == cancelled);
            // Status 0 means that the read had already been answered.
            let status = position.map_or(0, |position| {
                link.reads.remove(position);
                CANCELLED
            });
            return link
                .stream
                .write_all(&header(UNLINK_REPLY, sequence, status));
        }
        _ => return Err(io::ErrorKind::InvalidData.into()),
    }

    let is_read = field(12) == 1;
    let length = field(24) as usize;
    if length > MAX_TRANSFER {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut data = vec![0; if is_read { 0 } else { length }];
    read(stream, &mut data)?;

    match (field(16), is_read) {
        (0, _) => {
            let setup = request[40..].try_into().unwrap();
            let answer = usb::control(&mut portal.lock(), setup, &data);
            // Commands can change what the app shows, such as the light.
            portal.changed();
            let mut link = lock(link);
            match answer {
                Some(answer) if is_read => {
                    link.send_data(sequence, &answer[..answer.len().min(length)])
                }
                Some(_) => link.finish(sequence, Ok(length), &[]),
                None => link.finish(sequence, Err(STALLED), &[]),
            }
        }
        (1, true) => {
            lock(link).reads.push_back(PendingRead { sequence, length });
            read_waiting.notify_one();
            Ok(())
        }
        // Sound for the portal's speaker, which this portal doesn't have.
        (2, false) => lock(link).finish(sequence, Ok(length), &[]),
        _ => lock(link).finish(sequence, Err(STALLED), &[]),
    }
}
