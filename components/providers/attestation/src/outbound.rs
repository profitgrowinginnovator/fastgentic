//! Single-attempt A2A transport for independently approved artifacts.
//! The sender never follows redirects or retries a possibly accepted request.
use super::{Assignment, Signer, SigningKey, Value, inbox, json};
#[cfg(target_arch = "wasm32")]
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
};

pub(super) fn message(
    a: &Assignment,
    d: &inbox::Delivery,
    key: &SigningKey,
    receiver: &str,
    now: u64,
) -> Option<String> {
    inbox::validate_pair(a, d, &a.recipient, &a.peer, now, receiver)?;
    let sender = hex::encode(key.verifying_key().as_bytes());
    if [&a.author_key, &a.peer_key].contains(&&sender) || sender == receiver {
        return None;
    }
    let mut data = json!({"schema":"artifact.delivery@1","resource":d.resource,"recipient":a.recipient,"expires_ms":a.expires_ms});
    let mut document = data.clone();
    document["message_id"] = json!(d.task);
    document["payload"] = json!({"approval":d.approval,"countersignature":d.countersignature});
    let document = document.to_string();
    if document.len() > 4096 {
        return None;
    }
    data["payload"] = json!({"document":document,"signature":hex::encode(key.sign(document.as_bytes()).to_bytes())});
    Some(json!({"jsonrpc":"2.0","id":1,"method":"SendMessage","params":{"message":{"role":"ROLE_USER","messageId":d.task,"parts":[{"data":data}]}}}).to_string())
}

fn response(bytes: &[u8]) -> Option<String> {
    let (head, body) = std::str::from_utf8(bytes).ok()?.split_once("\r\n\r\n")?;
    let mut lines = head.split("\r\n");
    if head.len() > 4096 || lines.next()? != "HTTP/1.1 200 OK" {
        return None;
    }
    let mut length = None;
    for line in lines {
        let (name, value) = line.split_once(':')?;
        if name.eq_ignore_ascii_case("transfer-encoding") {
            return None;
        }
        if name.eq_ignore_ascii_case("content-length") {
            if length.is_some() {
                return None;
            }
            length = Some(value.trim().parse::<usize>().ok()?);
        }
    }
    if length? != body.len() || body.len() > 8192 {
        return None;
    }
    let result: Value = serde_json::from_str(body).ok()?;
    if result["jsonrpc"] != "2.0" || result["id"] != 1 || result.get("error").is_some() {
        return None;
    }
    let [part] = result["result"]["message"]["parts"].as_array()?.as_slice() else {
        return None;
    };
    Some(part.get("data")?.to_string())
}

// A supervised receiver briefly releases the port between listen windows.
// Only a refused handshake can be repeated. No request byte has been sent.
async fn connect<T, F, W, Pending>(mut open: F, mut wait: W) -> Option<T>
where
    F: FnMut() -> std::io::Result<T>,
    W: FnMut(u64) -> Pending,
    Pending: std::future::Future<Output = ()>,
{
    // Allow one supervised window for the next listener to bind under load.
    for delay_ms in [25, 50, 100, 200, 400, 800, 1500] {
        match open() {
            Ok(socket) => return Some(socket),
            Err(err) if err.kind() == std::io::ErrorKind::ConnectionRefused => {
                wait(delay_ms * 1_000_000).await;
            }
            Err(_) => return None,
        }
    }
    open().ok()
}

#[cfg(target_arch = "wasm32")]
pub(super) async fn send(addr: SocketAddr, token: &str, body: &str) -> Option<String> {
    if !addr.ip().is_loopback()
        || addr.port() == 0
        || token.len() != 64
        || !token.bytes().all(|c| c.is_ascii_hexdigit())
        || body.len() > 8192
    {
        return None;
    }
    let mut socket = connect(
        || TcpStream::connect(addr),
        wasip3::clocks::monotonic_clock::wait_for,
    )
    .await?;
    write!(socket,"POST /rpc HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {token}\r\nA2A-Version: 1.0\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len()).ok()?;
    let mut bytes = Vec::new();
    socket.take(12289).read_to_end(&mut bytes).ok()?;
    if bytes.len() > 12288 {
        return None;
    }
    response(&bytes)
}

#[test]
fn rejects_ambiguous_or_unmatched_reply() {
    let body = r#"{"jsonrpc":"2.0","id":1,"result":{"message":{"parts":[{"data":{"ack":true}}]}}}"#;
    let reply = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    assert_eq!(
        response(reply.as_bytes()).as_deref(),
        Some(r#"{"ack":true}"#)
    );
    for bad in [
        format!("{reply}x"),
        reply.replace("200 OK", "302 Found"),
        reply.replace(
            "Content-Length",
            "Transfer-Encoding: chunked\r\nContent-Length",
        ),
        reply.replace("\"id\":1", "\"id\":2"),
    ] {
        assert!(response(bad.as_bytes()).is_none());
    }
}

#[test]
fn only_refused_handshakes_wait_and_attempts_are_bounded() {
    use std::io::ErrorKind::{ConnectionRefused, ConnectionReset, PermissionDenied, TimedOut};
    use std::task::{Context, Poll, Waker};

    for (failure, succeeds_at, limit, expected) in [
        (ConnectionRefused, 1, 1, Some(1)),
        (ConnectionRefused, 3, 3, Some(3)),
        (ConnectionRefused, 8, 8, Some(8)),
        (ConnectionRefused, 9, 8, None),
        (ConnectionReset, 2, 1, None),
        (TimedOut, 2, 1, None),
        (PermissionDenied, 2, 1, None),
    ] {
        let mut attempts = 0;
        let mut delays = Vec::new();
        let result = {
            let mut future = std::pin::pin!(connect(
                || {
                    attempts += 1;
                    if attempts == succeeds_at {
                        Ok(attempts)
                    } else {
                        Err(failure.into())
                    }
                },
                |ns| {
                    delays.push(ns);
                    std::future::ready(())
                },
            ));
            future
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
        };
        assert_eq!(result, Poll::Ready(expected));
        assert_eq!(attempts, limit);
        assert_eq!(
            delays,
            [25, 50, 100, 200, 400, 800, 1500].map(|ms| ms * 1_000_000)[..limit - 1]
        );
    }
}
