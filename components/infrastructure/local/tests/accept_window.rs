#[path = "../src/mcp/accept_window.rs"]
mod accept_window;

use accept_window::{Poll, poll};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

#[test]
fn empty_window_waits_only_for_remaining_budget() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    for (remaining, expected) in [(3000, 50), (1, 1)] {
        let Poll::Sleep(delay) = poll(&listener, Duration::from_millis(remaining)).unwrap() else {
            panic!("empty listener should wait");
        };
        assert_eq!(delay, Duration::from_millis(expected));
    }
    assert!(matches!(
        poll(&listener, Duration::ZERO).unwrap(),
        Poll::Expired
    ));
}

#[test]
fn connection_queued_during_final_sleep_is_accepted_once() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    assert!(matches!(
        poll(&listener, Duration::from_millis(20)).unwrap(),
        Poll::Sleep(_)
    ));
    let mut sender = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    sender.write_all(b"one").unwrap();
    let Poll::Connected(mut peer) = poll(&listener, Duration::ZERO).unwrap() else {
        panic!("accepted handshake must survive the final polling interval");
    };
    peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let mut body = [0; 3];
    peer.read_exact(&mut body).unwrap();
    assert_eq!(&body, b"one");
    assert!(matches!(
        poll(&listener, Duration::ZERO).unwrap(),
        Poll::Expired
    ));
}
