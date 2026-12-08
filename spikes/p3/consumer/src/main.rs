use std::io::{Read, Write};
wit_bindgen::generate!({ path: "../wit", world: "consumer" });
use fastgentic::probe::{echo, host};
struct Consumer;
impl Guest for Consumer {
    async fn run(payload: Vec<u8>) -> Vec<u8> {
        echo::exchange(payload).await
    }
    async fn streaming(count: u32) -> (u32, u32, u32) {
        let (mut stream, done) = echo::source(count).await;
        host::pause(20).await;
        let (before, active) = echo::stats();
        assert_eq!(active, 1);
        let mut sum = 0;
        while let Some(byte) = stream.next().await {
            sum += byte as u32;
            host::pause(1).await;
        }
        (before, sum, done.await)
    }
    async fn cancel_stream() -> (u32, u32) {
        let (mut stream, done) = echo::source(100_000).await;
        assert_eq!(stream.next().await, Some(0));
        drop(stream);
        let sent = done.await;
        let (_, active) = echo::stats();
        (sent, active)
    }
    async fn nested(depth: u32, payload: Vec<u8>) -> Result<Vec<u8>, String> {
        if depth == 0 {
            Ok(echo::exchange(payload).await)
        } else {
            host::dispatch(depth, payload).await
        }
    }
    async fn concurrent(milliseconds: u32) -> u32 {
        host::pause(milliseconds).await;
        milliseconds
    }
    async fn hold() {
        host::pause(10_000).await;
    }
    async fn filesystem(path: String, write: bool) -> bool {
        let data = b"p3-durable-fixture";
        if write {
            let Ok(mut file) = std::fs::File::create(&path) else {
                return false;
            };
            if file.write_all(data).and_then(|_| file.sync_all()).is_err() {
                return false;
            }
        }
        std::fs::read(path).is_ok_and(|value| value == data)
    }
    async fn https(authority: String) -> Result<u16, String> {
        use wasip3::http::{
            client,
            types::{Fields, Request, Scheme},
        };
        let (writer, trailers) = wasip3::wit_future::new(|| Ok(None));
        drop(writer); // The future default resolves to Ok(None).
        let (request, sent) = Request::new(Fields::new(), None, trailers, None);
        request
            .set_scheme(Some(&Scheme::Https))
            .map_err(|_| "scheme")?;
        request
            .set_authority(Some(&authority))
            .map_err(|_| "authority")?;
        request.set_path_with_query(Some("/")).map_err(|_| "path")?;
        let response = client::send(request).await.map_err(|e| format!("{e:?}"))?;
        let status = response.get_status_code();
        drop(response);
        drop(sent);
        Ok(status)
    }
    async fn tcp(address: String) -> bool {
        let mut socket = match std::net::TcpStream::connect(&address) {
            Ok(socket) => socket,
            Err(error) => {
                eprintln!("TCP {address}: {error:?}");
                return false;
            }
        };
        let mut result = [0; 2];
        match socket
            .write_all(b"ok")
            .and_then(|_| socket.read_exact(&mut result))
        {
            Ok(()) => result == *b"ok",
            Err(error) => {
                eprintln!("TCP IO: {error:?}");
                false
            }
        }
    }
}
export!(Consumer);
fn main() {}
