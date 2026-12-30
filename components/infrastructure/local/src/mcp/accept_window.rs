use std::io::{ErrorKind, Result};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

pub(super) enum Poll {
    Connected(TcpStream),
    Sleep(Duration),
    Expired,
}

// A connection may have completed its handshake during the last sleep.
// Observe the backlog before expiring the lease. Never consume a request here.
pub(super) fn poll(listener: &TcpListener, remaining: Duration) -> Result<Poll> {
    match listener.accept() {
        Ok((stream, _)) => {
            stream.set_nonblocking(false)?;
            Ok(Poll::Connected(stream))
        }
        Err(error) if error.kind() == ErrorKind::WouldBlock => Ok(if remaining.is_zero() {
            Poll::Expired
        } else {
            Poll::Sleep(remaining.min(Duration::from_millis(50)))
        }),
        Err(error) => Err(error),
    }
}
