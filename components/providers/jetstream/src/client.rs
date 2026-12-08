//! Bounded request/reply subset of NATS over authenticated TLS.
use super::{Binding, ErrorCode, file};
use base64::{Engine, engine::general_purpose::STANDARD};
use rustls::{
    ClientConfig, ClientConnection, RootCertStore, StreamOwned,
    pki_types::{CertificateDer, ServerName},
};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    sync::Arc,
};
type Stream = BufReader<StreamOwned<ClientConnection, TcpStream>>;
pub struct Client {
    stream: Stream,
    inbox: String,
}
pub struct Message {
    pub subject: String,
    pub seq: u64,
    pub data: Vec<u8>,
}
fn unavailable(_: std::io::Error) -> ErrorCode {
    ErrorCode::Unavailable
}
fn line(reader: &mut impl BufRead) -> Result<String, ErrorCode> {
    let mut line = String::new();
    reader
        .take(8193)
        .read_line(&mut line)
        .map_err(unavailable)?;
    if line.len() > 8192 {
        return Err(ErrorCode::Exhausted);
    }
    Ok(line
        .strip_suffix("\r\n")
        .ok_or(ErrorCode::Incompatible)?
        .to_owned())
}
impl Client {
    pub fn connect(cfg: &Binding) -> Result<Self, ErrorCode> {
        let socket = TcpStream::connect(cfg.endpoint).map_err(unavailable)?;
        let mut greeting = BufReader::new(socket);
        let info = line(&mut greeting)?;
        let info: Value =
            serde_json::from_str(info.strip_prefix("INFO ").ok_or(ErrorCode::Incompatible)?)
                .map_err(|_| ErrorCode::Incompatible)?;
        if info["tls_required"] != true || !greeting.buffer().is_empty() {
            return Err(ErrorCode::Incompatible);
        }
        let mut roots = RootCertStore::empty();
        roots
            .add(CertificateDer::from(file("ca.der", 65536)?))
            .map_err(|_| ErrorCode::Incompatible)?;
        let client = ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let name =
            ServerName::try_from(cfg.server_name.clone()).map_err(|_| ErrorCode::Incompatible)?;
        let conn =
            ClientConnection::new(Arc::new(client), name).map_err(|_| ErrorCode::Incompatible)?;
        let mut tls = StreamOwned::new(conn, greeting.into_inner());
        let password =
            String::from_utf8(file("password", 1024)?).map_err(|_| ErrorCode::Incompatible)?;
        let options = json!({"verbose":false,"pedantic":true,"headers":true,"user":cfg.user,"pass":password,"tls_required":true});
        let inbox = format!(
            "_INBOX.{}",
            hex::encode(wasip3::random::random::get_random_bytes(24))
        );
        write!(tls, "CONNECT {options}\r\nSUB {inbox} 1\r\nPING\r\n")
            .and_then(|_| tls.flush())
            .map_err(unavailable)?;
        let mut stream = BufReader::new(tls);
        match line(&mut stream)?.as_str() {
            "PONG" => Ok(Self { stream, inbox }),
            s if s.starts_with("-ERR") => Err(ErrorCode::Denied),
            _ => Err(ErrorCode::Incompatible),
        }
    }
    fn request(&mut self, subject: &str, data: &[u8], create: bool) -> Result<Value, ErrorCode> {
        let socket = self.stream.get_mut();
        if create {
            let header = b"NATS/1.0\r\nNats-Expected-Last-Subject-Sequence: 0\r\n\r\n";
            write!(
                socket,
                "HPUB {subject} {} {} {}\r\n",
                self.inbox,
                header.len(),
                header.len() + data.len()
            )
            .and_then(|_| socket.write_all(header))
            .map_err(unavailable)?;
        } else {
            write!(socket, "PUB {subject} {} {}\r\n", self.inbox, data.len())
                .map_err(unavailable)?;
        }
        socket
            .write_all(data)
            .and_then(|_| socket.write_all(b"\r\n"))
            .and_then(|_| socket.flush())
            .map_err(unavailable)?;
        for _ in 0..16 {
            let header = line(&mut self.stream)?;
            if header == "PING" {
                let s = self.stream.get_mut();
                s.write_all(b"PONG\r\n")
                    .and_then(|_| s.flush())
                    .map_err(unavailable)?;
                continue;
            }
            if header.starts_with("-ERR") {
                return Err(ErrorCode::Denied);
            }
            let fields = header.split_ascii_whitespace().collect::<Vec<_>>();
            let ["MSG", inbox, "1", len] = fields.as_slice() else {
                return Err(ErrorCode::Unavailable);
            };
            if *inbox != self.inbox {
                return Err(ErrorCode::Incompatible);
            }
            let size = len.parse::<usize>().map_err(|_| ErrorCode::Incompatible)?;
            if size > 32768 {
                return Err(ErrorCode::Exhausted);
            }
            let mut bytes = vec![0; size + 2];
            self.stream.read_exact(&mut bytes).map_err(unavailable)?;
            if &bytes[size..] != b"\r\n" {
                return Err(ErrorCode::Incompatible);
            }
            return serde_json::from_slice(&bytes[..size]).map_err(|_| ErrorCode::Incompatible);
        }
        Err(ErrorCode::Exhausted)
    }
    pub fn fetch(&mut self, stream: &str, selector: Value) -> Result<Option<Message>, ErrorCode> {
        let v = self.request(
            &format!("$JS.API.STREAM.MSG.GET.{stream}"),
            selector.to_string().as_bytes(),
            false,
        )?;
        if v["error"]["err_code"] == 10037 {
            return Ok(None);
        }
        let m = &v["message"];
        let encoded = m["data"].as_str().unwrap_or("");
        let data = STANDARD
            .decode(encoded)
            .map_err(|_| ErrorCode::Incompatible)?;
        Ok(Some(Message {
            seq: m["seq"].as_u64().ok_or(ErrorCode::Unavailable)?,
            subject: m["subject"]
                .as_str()
                .ok_or(ErrorCode::Unavailable)?
                .to_owned(),
            data,
        }))
    }
    pub fn last(&mut self, stream: &str, subject: &str) -> Result<Option<Message>, ErrorCode> {
        let msg = self.fetch(stream, json!({"last_by_subj":subject}))?;
        if msg.as_ref().is_some_and(|m| m.subject != subject) {
            return Err(ErrorCode::Incompatible);
        }
        Ok(msg)
    }
    pub fn put_once(&mut self, stream: &str, subject: &str, data: &[u8]) -> Result<(), ErrorCode> {
        let ack = self.request(subject, data, true)?;
        if ack["stream"] == stream && ack["seq"].as_u64().is_some() {
            return Ok(());
        }
        if ack["error"]["err_code"] != 10071 {
            return Err(ErrorCode::Unavailable);
        }
        match self.last(stream, subject)? {
            Some(m) if m.data == data => Ok(()),
            _ => Err(ErrorCode::Conflict),
        }
    }
    pub fn remove(&mut self, stream: &str, seq: u64) -> Result<(), ErrorCode> {
        let ack = self.request(
            &format!("$JS.API.STREAM.MSG.DELETE.{stream}"),
            json!({"seq":seq}).to_string().as_bytes(),
            false,
        )?;
        if ack["success"] == true || ack["error"]["err_code"] == 10037 {
            Ok(())
        } else {
            Err(ErrorCode::Unavailable)
        }
    }
}
