//! Plays the part of the PC's USB stack, and then of the game, over a real connection.

use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    net::{Ipv4Addr, TcpStream},
    time::Instant,
};

use super::*;
use crate::test_support::{TempDir, write_figure};

struct Reply {
    status: i32,
    data: Vec<u8>,
}

struct Host {
    stream: TcpStream,
    sequence: u32,
    /// Replies that arrived while waiting for another one.
    replies: HashMap<u32, Reply>,
    /// Sends everything in small pieces, as a network may.
    fragmented: bool,
    /// Which requests expect data back, because replies don't say.
    reads: Vec<u32>,
}

fn operation(server: &usbip::Server, code: u16, bus_id: Option<&str>) -> TcpStream {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, server.port())).unwrap();
    stream.set_nodelay(true).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut request = vec![0x01, 0x11];
    request.extend(code.to_be_bytes());
    request.extend([0; 4]);
    if let Some(bus_id) = bus_id {
        request.extend(bus_id.bytes());
        request.resize(40, 0);
    }
    stream.write_all(&request).unwrap();
    stream
}

fn read<const LENGTH: usize>(stream: &mut TcpStream) -> [u8; LENGTH] {
    let mut data = [0; LENGTH];
    stream.read_exact(&mut data).unwrap();
    data
}

fn u32_at(data: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(data[at..at + 4].try_into().unwrap())
}

impl Host {
    fn attach(server: &usbip::Server) -> Option<Self> {
        let mut stream = operation(server, 0x8003, Some(usbip::BUS_ID));
        let accepted = u32_at(&read::<8>(&mut stream), 4) == 0;
        accepted.then(|| {
            let record = read::<312>(&mut stream);
            assert_eq!(record[300..304], [0x14, 0x30, 0x01, 0x50]);
            Self {
                stream,
                sequence: 0,
                replies: HashMap::new(),
                fragmented: false,
                reads: Vec::new(),
            }
        })
    }

    fn send(&mut self, fields: [u32; 7], setup: [u8; 8], data: &[u8]) {
        let mut message: Vec<u8> = fields.into_iter().flat_map(u32::to_be_bytes).collect();
        message.resize(40, 0);
        message.extend(setup);
        message.extend(data);
        let piece = if self.fragmented { 7 } else { message.len() };
        for piece in message.chunks(piece) {
            self.stream.write_all(piece).unwrap();
            if self.fragmented {
                thread::sleep(Duration::from_millis(1));
            }
        }
    }

    fn submit(&mut self, endpoint: u32, length: Result<u32, &[u8]>, setup: [u8; 8]) -> u32 {
        self.sequence += 1;
        let (is_read, length, data) = match length {
            Ok(length) => (1, length, &[][..]),
            Err(data) => (0, data.len() as u32, data),
        };
        if is_read == 1 {
            self.reads.push(self.sequence);
        }
        let fields = [1, self.sequence, 0x10001, is_read, endpoint, 0, length];
        self.send(fields, setup, data);
        self.sequence
    }

    fn cancel(&mut self, sequence: u32) -> u32 {
        self.sequence += 1;
        self.send([2, self.sequence, 0x10001, 0, 0, sequence, 0], [0; 8], &[]);
        self.sequence
    }

    fn wait(&mut self, sequence: u32) -> Reply {
        loop {
            if let Some(reply) = self.replies.remove(&sequence) {
                return reply;
            }
            let header = read::<48>(&mut self.stream);
            let answered = u32_at(&header, 4);
            let length = if self.reads.contains(&answered) {
                u32_at(&header, 24) as usize
            } else {
                0
            };
            let mut data = vec![0; length];
            self.stream.read_exact(&mut data).unwrap();
            let status = u32_at(&header, 20) as i32;
            self.replies.insert(answered, Reply { status, data });
        }
    }

    /// Sends a game's command and returns its status.
    fn command(&mut self, command: &[u8]) -> i32 {
        let setup = [0x21, 9, 0, 2, 0, 0, command.len() as u8, 0];
        let sequence = self.submit(0, Err(command), setup);
        self.wait(sequence).status
    }

    fn report(&mut self) -> Vec<u8> {
        let sequence = self.submit(1, Ok(32), [0; 8]);
        self.wait(sequence).data
    }

    fn answer_to(&mut self, command: &[u8]) -> Vec<u8> {
        assert_eq!(self.command(command), 0);
        let answer = self.report();
        assert_eq!(answer[0], command[0], "answers come on the very next read");
        answer
    }

    fn activate(&mut self) {
        assert_eq!(self.answer_to(&[b'A', 1])[..4], [b'A', 1, 0xff, 0x77]);
    }

    /// What the slot goes through until it reaches `end`.
    fn presence_until(&mut self, slot: usize, end: u32) -> Vec<u32> {
        let mut seen = Vec::new();
        for _ in 0..100 {
            let report = self.report();
            assert_eq!(report[0], b'S');
            let bits = u32::from_le_bytes(report[1..5].try_into().unwrap());
            let presence = (bits >> (slot * 2)) & 3;
            if seen.last() != Some(&presence) {
                seen.push(presence);
            }
            if presence == end {
                return seen;
            }
        }
        panic!("slot {slot} never got to {end}, only {seen:?}");
    }
}

struct Setup {
    dir: TempDir,
    service: PortalService,
    server: usbip::Server,
}

fn setup() -> Setup {
    let dir = TempDir::new();
    write_figure(dir.path(), "Spyro", 0x10);
    write_figure(dir.path(), "Gill Grunt", 0x0e);
    write_figure(dir.path(), "Trigger Happy", 0x13);
    let service = PortalService::default();
    let server = usbip::Server::start(service.shared.clone()).unwrap();
    Setup {
        dir,
        service,
        server,
    }
}

impl Setup {
    fn figure(&self, name: &str) -> std::path::PathBuf {
        self.dir.path().join(format!("{name}.sky"))
    }

    fn slots(&self) -> Vec<(usize, String)> {
        let figures = self.service.state().figures;
        figures.into_iter().map(|f| (f.slot, f.name)).collect()
    }
}

fn wait_for(condition: impl Fn() -> bool) {
    let start = Instant::now();
    while !condition() {
        assert!(start.elapsed() < Duration::from_secs(5), "timed out");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_driver_finds_and_attaches_one_portal() {
    let setup = setup();
    let list = read::<328>(&mut operation(&setup.server, 0x8005, None));
    assert_eq!(u32_at(&list, 4), 0);
    assert_eq!(u32_at(&list, 8), 1);
    assert_eq!(list[12 + 300..12 + 304], [0x14, 0x30, 0x01, 0x50]);

    let mut wrong = operation(&setup.server, 0x8003, Some("9-9"));
    assert_ne!(u32_at(&read::<8>(&mut wrong), 4), 0);

    let host = Host::attach(&setup.server).unwrap();
    assert_eq!(setup.service.state().connection, Connection::Connected);
    assert!(Host::attach(&setup.server).is_none(), "only one at a time");
    drop(host);
    wait_for(|| setup.service.state().connection == Connection::Unplugged);
}

#[test]
fn the_pc_sets_up_the_device() {
    let setup = setup();
    let mut host = Host::attach(&setup.server).unwrap();
    let descriptor = host.submit(0, Ok(64), [0x80, 6, 0, 1, 0, 0, 64, 0]);
    assert_eq!(host.wait(descriptor).data.len(), 18);
    let start = host.submit(0, Ok(9), [0x80, 6, 0, 2, 0, 0, 9, 0]);
    assert_eq!(host.wait(start).data.len(), 9, "cut to what was asked for");
    let unknown = host.submit(0, Ok(10), [0x80, 6, 0, 6, 0, 0, 10, 0]);
    assert_eq!(host.wait(unknown).status, -32);
    let configure = host.submit(0, Err(&[]), [0, 9, 1, 0, 0, 0, 0, 0]);
    assert_eq!(host.wait(configure).status, 0);
    assert_eq!(host.command(&[0x7a, 0]), -32);
    let sound = host.submit(2, Err(&[0; 64]), [0; 8]);
    assert_eq!(host.wait(sound).status, 0);
}

#[test]
fn a_game_plays_with_figures() {
    let setup = setup();
    let mut host = Host::attach(&setup.server).unwrap();
    host.activate();
    host.command(&[b'C', 1, 2, 3]);
    let state = setup.service.state();
    assert_eq!((state.in_game, state.light), (true, Some([1, 2, 3])));

    setup.service.place(&setup.figure("Spyro")).unwrap();
    assert_eq!(host.presence_until(0, 1), [3, 1]);
    let mut expected = fs::read(setup.figure("Spyro")).unwrap();
    for block in 0..64u8 {
        let answer = host.answer_to(&[b'Q', 0x10, block]);
        assert_eq!(answer[1..3], [0x10, block]);
        assert_eq!(answer[3..19], expected[usize::from(block) * 16..][..16]);
    }

    let save = [&[b'W', 0x10, 9], &b"SKYLAUNCHER-SAVE"[..]].concat();
    assert_eq!(host.answer_to(&save)[..3], [b'W', 0x10, 9]);
    expected[144..160].copy_from_slice(b"SKYLAUNCHER-SAVE");
    assert_eq!(fs::read(setup.figure("Spyro")).unwrap(), expected);

    setup.service.place(&setup.figure("Trigger Happy")).unwrap();
    host.presence_until(1, 1);
    assert_eq!(setup.slots().len(), 2);
    setup.service.remove(1).unwrap();
    assert_eq!(host.presence_until(1, 0), [2, 0]);
}

#[test]
fn quick_swaps_always_show_the_right_figure() {
    let setup = setup();
    let mut host = Host::attach(&setup.server).unwrap();
    host.activate();
    setup.service.place(&setup.figure("Spyro")).unwrap();
    for turn in 0..10 {
        let (name, id) = [("Gill Grunt", 0x0e), ("Spyro", 0x10)][turn % 2];
        let old = setup.slots()[0].0;
        setup.service.swap(old, &setup.figure(name)).unwrap();
        let [(slot, shown)] = &setup.slots()[..] else {
            panic!("one figure in, one figure out");
        };
        assert_eq!(shown, name);
        assert_eq!(host.presence_until(*slot, 1).last(), Some(&1));
        let answer = host.answer_to(&[b'Q', 0x10 | *slot as u8, 1]);
        assert_eq!(answer[3], id);
    }
}

#[test]
fn a_waiting_read_can_be_cancelled() {
    let setup = setup();
    let mut host = Host::attach(&setup.server).unwrap();
    host.activate();
    let mut cancelled = 0;
    for _ in 0..200 {
        let read = host.submit(1, Ok(32), [0; 8]);
        let cancel = host.cancel(read);
        match host.wait(cancel).status {
            -104 => {
                cancelled += 1;
                assert!(!host.replies.contains_key(&read));
            }
            // The answer won the race, so it must have come first.
            0 => assert!(host.replies.remove(&read).is_some()),
            other => panic!("unexpected status {other}"),
        }
    }
    assert!(cancelled > 0);
    // No cancelled read is answered late: the next replies are for new reads.
    let last = host.sequence;
    host.report();
    assert!(host.replies.keys().all(|&sequence| sequence > last));
}

#[test]
fn figures_and_saves_survive_unplugging_and_a_slow_connection() {
    let setup = setup();
    let mut host = Host::attach(&setup.server).unwrap();
    host.activate();
    setup.service.place(&setup.figure("Spyro")).unwrap();
    host.presence_until(0, 1);
    let save = [&[b'W', 0x10, 9], &b"SKYLAUNCHER-SAVE"[..]].concat();
    host.answer_to(&save);
    drop(host);
    wait_for(|| setup.service.state().connection == Connection::Unplugged);
    assert!(!setup.service.state().in_game);

    let mut host = Host::attach(&setup.server).unwrap();
    host.fragmented = true;
    host.activate();
    assert_eq!(host.presence_until(0, 1), [3, 1]);
    assert_eq!(host.answer_to(&[b'Q', 0x10, 9])[3..19], save[3..]);
}

#[test]
fn stopping_the_server_unplugs_the_portal() {
    let Setup {
        dir: _dir,
        service,
        server,
    } = setup();
    let mut host = Host::attach(&server).unwrap();
    drop(server);
    // At once, or plugging in again right away would do nothing.
    assert_eq!(service.state().connection, Connection::Unplugged);
    assert_eq!(host.stream.read(&mut [0]).unwrap_or(0), 0);
}

#[test]
fn the_app_hears_about_changes_once() {
    let service = Arc::new(PortalService::default());
    let (sender, states) = std::sync::mpsc::channel();
    let watched = service.clone();
    thread::spawn(move || watched.watch(|state| sender.send(state).unwrap()));
    let dir = TempDir::new();
    service
        .place(&write_figure(dir.path(), "Spyro", 0x10))
        .unwrap();
    let state = states.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(state.figures[0].name, "Spyro");
    service.shared.changed();
    assert!(states.recv_timeout(Duration::from_millis(400)).is_err());
}

#[test]
fn the_app_hears_when_a_game_closes() {
    let Setup {
        dir: _dir,
        service,
        server,
    } = setup();
    let service = Arc::new(service);
    let mut host = Host::attach(&server).unwrap();
    host.activate();
    host.command(&[b'C', 1, 2, 3]);
    let (sender, states) = std::sync::mpsc::channel();
    let watched = service.clone();
    thread::spawn(move || watched.watch(|state| sender.send(state).unwrap()));
    let playing = states.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!((playing.in_game, playing.light), (true, Some([1, 2, 3])));

    // A closed game says nothing. It only stops reading, and the portal stays plugged in.
    let closed = states.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!((closed.in_game, closed.light), (false, None));
    assert_eq!(closed.connection, Connection::Connected);
}

#[test]
fn state_matches_the_shape_the_frontend_expects() {
    let state = serde_json::to_value(PortalService::default().state()).unwrap();
    assert_eq!(
        state,
        serde_json::json!({
            "connection": "unplugged",
            "problem": null,
            "inGame": false,
            "light": null,
            "figures": [],
            "saveError": null,
        })
    );
}
