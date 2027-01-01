use std::{
    io::{BufRead, BufReader},
    net::Shutdown,
    sync::mpsc::Receiver,
};

use super::*;

/// A companion on this computer only, which answers with the request's method and path.
fn started() -> (Companion, Receiver<usize>) {
    let companion = Companion::default();
    let (counted, counts) = mpsc::channel();
    companion
        .start(
            Ipv4Addr::LOCALHOST.into(),
            |path| match path {
                "/" => Some(Response::file(
                    "text/html",
                    b"<p>the page</p>".into(),
                    false,
                )),
                "/assets/app.js" => Some(Response::file("text/javascript", b"run()".into(), true)),
                _ => None,
            },
            |request| match request.path.as_str() {
                "/api/state" => Response::json(&"first"),
                "/api/refuse" => Response::error(409, "The portal is full."),
                _ => Response::json(&(&request.method, &request.path, request.body.len())),
            },
            move |phones| counted.send(phones).unwrap(),
        )
        .unwrap();
    (companion, counts)
}

fn address(companion: &Companion) -> SocketAddr {
    lock(&companion.0).as_ref().unwrap().address
}

fn key(companion: &Companion) -> String {
    let url = companion.status().unwrap().url;
    url.split_once("?k=").unwrap().1.into()
}

/// Sends a request and returns the whole answer.
fn send(companion: &Companion, request: &str) -> String {
    let mut stream = TcpStream::connect(address(companion)).unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

#[test]
fn the_page_is_free_to_read_but_everything_else_needs_the_key() {
    let (companion, _counts) = started();
    let key = key(&companion);
    assert_eq!(key.len(), 32);

    let page = send(&companion, "GET / HTTP/1.1\r\nHost: pc\r\n\r\n");
    assert!(page.starts_with("HTTP/1.1 200 OK\r\n"));
    assert!(page.contains("Content-Type: text/html\r\n"));
    assert!(page.contains("Cache-Control: no-store\r\n"));
    assert!(page.contains("Referrer-Policy: no-referrer\r\n"));
    assert!(page.contains("Content-Security-Policy: default-src 'self'; "));
    assert!(page.ends_with("\r\n\r\n<p>the page</p>"));
    // What the page is made of has a new address whenever it changes.
    let script = send(&companion, "GET /assets/app.js HTTP/1.1\r\n\r\n");
    assert!(script.contains("Cache-Control: private, max-age=86400, immutable\r\n"));
    assert!(script.ends_with("\r\n\r\nrun()"));

    for request in [
        "GET /api/figures HTTP/1.1\r\n\r\n".to_owned(),
        "GET /api/figures?k= HTTP/1.1\r\n\r\n".to_owned(),
        format!("GET /api/figures?k={}x HTTP/1.1\r\n\r\n", &key[..31]),
        format!("GET /api/events?k={key}0 HTTP/1.1\r\n\r\n"),
        format!("POST /?k={}x HTTP/1.1\r\n\r\n", &key[..31]),
        // Only reading is free.
        "POST / HTTP/1.1\r\n\r\n".to_owned(),
    ] {
        let answer = send(&companion, &request);
        assert!(
            answer.starts_with("HTTP/1.1 403 Forbidden\r\n"),
            "{request}"
        );
        assert!(answer.ends_with(r#"{"error":"Scan the code in Skylauncher again."}"#));
    }

    let answer = send(
        &companion,
        &format!("GET /api/figures?other=1&k={key} HTTP/1.1\r\n\r\n"),
    );
    assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"));
    assert!(answer.ends_with(r#"["GET","/api/figures",0]"#));
    companion.stop();
}

#[test]
fn requests_carry_their_body_and_errors_carry_their_message() {
    let (companion, _counts) = started();
    let key = key(&companion);
    let answer = send(
        &companion,
        &format!("POST /api/place?k={key} HTTP/1.1\r\ncontent-LENGTH: 11\r\n\r\n{{\"id\":\"ab\"}}"),
    );
    assert!(answer.ends_with(r#"["POST","/api/place",11]"#));

    let answer = send(
        &companion,
        &format!("POST /api/refuse?k={key} HTTP/1.1\r\n\r\n"),
    );
    assert!(answer.starts_with("HTTP/1.1 409 Error\r\n"));
    assert!(answer.ends_with(r#"{"error":"The portal is full."}"#));

    // Too much to be a figure's ID, and not a request at all.
    let long = format!(
        "POST /api/place?k={key} HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
        MAX_BODY + 1
    );
    assert!(send(&companion, &long).starts_with("HTTP/1.1 400 "));
    assert!(send(&companion, "hello\r\n\r\n").starts_with("HTTP/1.1 400 "));
    companion.stop();
}

#[test]
fn phones_get_the_state_first_and_then_every_change_until_it_stops() {
    let (companion, counts) = started();
    assert_eq!(companion.status().unwrap().phones, 0);
    let mut stream = TcpStream::connect(address(&companion)).unwrap();
    write!(
        stream,
        "GET /api/events?k={} HTTP/1.1\r\n\r\n",
        key(&companion)
    )
    .unwrap();
    let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
    let mut next = || lines.next().unwrap().unwrap();

    assert_eq!(next(), "HTTP/1.1 200 OK");
    assert_eq!(next(), "Content-Type: text/event-stream");
    while !next().is_empty() {}
    assert_eq!(next(), r#"data: "first""#);
    assert_eq!(next(), "");
    assert_eq!(counts.recv(), Ok(1));
    assert_eq!(companion.status().unwrap().phones, 1);

    companion.publish(&["Spyro"]);
    assert_eq!(next(), r#"data: ["Spyro"]"#);
    assert_eq!(next(), "");

    companion.announce("figures");
    assert_eq!(next(), "event: figures");
    assert_eq!(next(), "data: changed");
    assert_eq!(next(), "");

    // A phone that left is forgotten at the next change.
    stream.shutdown(Shutdown::Both).unwrap();
    companion.publish(&"second");
    companion.publish(&"third");
    assert_eq!(counts.recv(), Ok(0));
    assert_eq!(companion.status().unwrap().phones, 0);
    companion.stop();
}

#[test]
fn stopping_ends_every_connection_and_a_new_start_has_a_new_key() {
    let (companion, _counts) = started();
    let (old_address, old_key) = (address(&companion), key(&companion));
    let mut stream = TcpStream::connect(old_address).unwrap();
    write!(stream, "GET /api/events?k={old_key} HTTP/1.1\r\n\r\n").unwrap();
    let mut first = [0; 15];
    stream.read_exact(&mut first).unwrap();
    assert_eq!(&first, b"HTTP/1.1 200 OK");

    companion.stop();
    assert_eq!(companion.status(), None);
    // The rest of what it had sent, and then the end.
    let mut rest = String::new();
    stream.read_to_string(&mut rest).unwrap();
    assert!(rest.ends_with("data: \"first\"\n\n"));
    companion.publish(&"nobody is listening");

    companion
        .start(
            Ipv4Addr::LOCALHOST.into(),
            |_| None,
            |_| Response::not_found(),
            |_| {},
        )
        .unwrap();
    assert_ne!(key(&companion), old_key);
    companion.stop();
}

#[test]
fn the_address_in_the_code_is_the_one_it_answers_on() {
    let (companion, _counts) = started();
    let status = companion.status().unwrap();
    let address = address(&companion);
    assert!(address.ip().is_loopback());
    assert!(status.url.starts_with(&format!("http://{address}/?k=")));
    assert_eq!(Some(status.code), qr::encode(&status.url));
    companion.stop();
}
