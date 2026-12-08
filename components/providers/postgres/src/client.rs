//! One bounded PostgreSQL session. The service can be a transaction-pooling PgBouncer endpoint.
use super::{Binding, Column, ErrorCode, Value};
use bytes::BytesMut;
use fallible_iterator::FallibleIterator;
use postgres_protocol::{
    IsNull,
    authentication::sasl::{ChannelBinding, ScramSha256},
    message::{backend::Message, frontend},
};
use rustls::{
    ClientConfig, ClientConnection, RootCertStore, StreamOwned,
    pki_types::{CertificateDer, ServerName},
};
use std::{
    io::{Read, Write},
    net::TcpStream,
    sync::Arc,
};

type Tls = StreamOwned<ClientConnection, TcpStream>;
pub struct Client(Tls);

impl Client {
    pub fn connect(binding: &Binding) -> Result<Self, ErrorCode> {
        let mut roots = RootCertStore::empty();
        roots
            .add(CertificateDer::from(super::file("ca.der", 65536)?))
            .map_err(|_| ErrorCode::Incompatible)?;
        let cfg = ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let name = ServerName::try_from(binding.server_name.clone())
            .map_err(|_| ErrorCode::Incompatible)?;
        let tls =
            ClientConnection::new(Arc::new(cfg), name).map_err(|_| ErrorCode::Incompatible)?;
        let mut socket =
            TcpStream::connect(binding.endpoint).map_err(|_| ErrorCode::Unavailable)?;
        socket
            .write_all(&[0, 0, 0, 8, 4, 210, 22, 47])
            .map_err(|_| ErrorCode::Unavailable)?;
        let mut reply = [0u8];
        socket
            .read_exact(&mut reply)
            .map_err(|_| ErrorCode::Unavailable)?;
        if reply != *b"S" {
            return Err(ErrorCode::Incompatible);
        }
        let mut client = Self(StreamOwned::new(tls, socket));
        let mut buf = BytesMut::new();
        frontend::startup_message(
            [
                ("user", binding.user.as_str()),
                ("database", binding.database.as_str()),
                ("client_encoding", "UTF8"),
            ],
            &mut buf,
        )
        .map_err(|_| ErrorCode::Incompatible)?;
        client.send(&buf)?;
        let mut scram = None;
        let mut verified = false;
        let mut authenticated = false;
        for _ in 0..64 {
            buf.clear();
            match client.message()? {
                Message::AuthenticationSasl(methods) if scram.is_none() && !verified => {
                    if !methods
                        .mechanisms()
                        .any(|m| Ok(m == "SCRAM-SHA-256"))
                        .map_err(|_| ErrorCode::Incompatible)?
                    {
                        return Err(ErrorCode::Incompatible);
                    }
                    let password = super::file("password", 1024)?;
                    let state = ScramSha256::new(&password, ChannelBinding::unsupported());
                    frontend::sasl_initial_response("SCRAM-SHA-256", state.message(), &mut buf)
                        .map_err(|_| ErrorCode::Internal)?;
                    scram = Some(state);
                }
                Message::AuthenticationSaslContinue(challenge) => {
                    let state = scram.as_mut().ok_or(ErrorCode::Incompatible)?;
                    state
                        .update(challenge.data())
                        .map_err(|_| ErrorCode::Denied)?;
                    frontend::sasl_response(state.message(), &mut buf)
                        .map_err(|_| ErrorCode::Internal)?;
                }
                Message::AuthenticationSaslFinal(proof) => {
                    scram
                        .take()
                        .ok_or(ErrorCode::Incompatible)?
                        .finish(proof.data())
                        .map_err(|_| ErrorCode::Denied)?;
                    verified = true;
                }
                Message::AuthenticationOk if verified => authenticated = true,
                Message::ParameterStatus(_)
                | Message::BackendKeyData(_)
                | Message::NoticeResponse(_) => {}
                Message::ReadyForQuery(state) if authenticated && state.status() == b'I' => {
                    return Ok(client);
                }
                Message::ErrorResponse(_) => return Err(ErrorCode::Denied),
                _ => return Err(ErrorCode::Incompatible),
            }
            if !buf.is_empty() {
                client.send(&buf)?;
            }
        }
        Err(ErrorCode::Exhausted)
    }
    fn send(&mut self, buf: &[u8]) -> Result<(), ErrorCode> {
        self.0
            .write_all(buf)
            .and_then(|_| self.0.flush())
            .map_err(|_| ErrorCode::Unavailable)
    }
    fn message(&mut self) -> Result<Message, ErrorCode> {
        let mut head = [0; 5];
        self.0
            .read_exact(&mut head)
            .map_err(|_| ErrorCode::Unavailable)?;
        let size = u32::from_be_bytes(head[1..].try_into().unwrap()) as usize;
        if !(4..=65536).contains(&size) {
            return Err(ErrorCode::Exhausted);
        }
        let mut buf = BytesMut::from(&head[..]);
        buf.resize(size + 1, 0);
        self.0
            .read_exact(&mut buf[5..])
            .map_err(|_| ErrorCode::Unavailable)?;
        Message::parse(&mut buf)
            .map_err(|_| ErrorCode::Incompatible)?
            .ok_or(ErrorCode::Incompatible)
    }
    pub fn query(
        &mut self,
        sql: &str,
        params: &[Value],
        expected: Option<&[Column]>,
    ) -> Result<Vec<Vec<Value>>, ErrorCode> {
        self.query_bounded(sql, params, expected, 8192, 24000)
    }
    pub fn state_query(
        &mut self,
        sql: &str,
        params: &[Value],
    ) -> Result<Vec<Vec<Value>>, ErrorCode> {
        self.query_bounded(sql, params, None, 64000, 65536)
    }
    fn query_bounded(
        &mut self,
        sql: &str,
        params: &[Value],
        expected: Option<&[Column]>,
        max_cell: usize,
        max_total: usize,
    ) -> Result<Vec<Vec<Value>>, ErrorCode> {
        let mut buf = BytesMut::new();
        frontend::parse("", sql, [], &mut buf).map_err(|_| ErrorCode::InvalidInput)?;
        frontend::bind(
            "",
            "",
            [],
            params,
            |v, dst| {
                match v {
                    Value::Null => return Ok(IsNull::Yes),
                    Value::String(s) => dst.extend_from_slice(s.as_bytes()),
                    Value::Number(n) if n.is_i64() => {
                        dst.extend_from_slice(n.to_string().as_bytes())
                    }
                    Value::Bool(b) => dst.extend_from_slice(if *b { b"true" } else { b"false" }),
                    _ => return Err("unsupported parameter type".into()),
                }
                Ok(IsNull::No)
            },
            [],
            &mut buf,
        )
        .map_err(|_| ErrorCode::InvalidInput)?;
        frontend::describe(b'P', "", &mut buf).map_err(|_| ErrorCode::Internal)?;
        frontend::execute("", 129, &mut buf).map_err(|_| ErrorCode::Internal)?;
        frontend::sync(&mut buf);
        self.send(&buf)?;
        let mut types = Vec::new();
        let mut rows = Vec::new();
        let mut total = 0;
        for _ in 0..512 {
            match self.message()? {
                Message::RowDescription(description) => {
                    let mut fields = description.fields();
                    while let Some(f) = fields.next().map_err(|_| ErrorCode::Incompatible)? {
                        let kind = match f.type_oid() {
                            16 => "boolean",
                            20 | 21 | 23 => "integer",
                            19 | 25 | 1043 => "text",
                            _ => return Err(ErrorCode::Incompatible),
                        };
                        if types.len() >= 32
                            || expected.is_some_and(|cols| {
                                cols.get(types.len())
                                    .is_none_or(|c| c.0 != f.name() || c.1 != kind)
                            })
                        {
                            return Err(ErrorCode::Incompatible);
                        }
                        types.push(kind);
                    }
                }
                Message::DataRow(row) => {
                    let mut values = Vec::new();
                    let mut ranges = row.ranges();
                    while let Some(range) = ranges.next().map_err(|_| ErrorCode::Incompatible)? {
                        let kind = types.get(values.len()).ok_or(ErrorCode::Incompatible)?;
                        let value = if let Some(range) = range {
                            let text = std::str::from_utf8(&row.buffer()[range])
                                .map_err(|_| ErrorCode::Incompatible)?;
                            total += text.len();
                            if text.len() > max_cell || total > max_total {
                                return Err(ErrorCode::Exhausted);
                            }
                            match *kind {
                                "boolean" if text == "t" || text == "f" => Value::Bool(text == "t"),
                                "integer" => Value::from(
                                    text.parse::<i64>().map_err(|_| ErrorCode::Incompatible)?,
                                ),
                                "text" => Value::from(text),
                                _ => return Err(ErrorCode::Incompatible),
                            }
                        } else {
                            Value::Null
                        };
                        values.push(value);
                    }
                    if values.len() != types.len() || rows.len() >= 128 {
                        return Err(ErrorCode::Exhausted);
                    }
                    rows.push(values);
                }
                Message::ReadyForQuery(_)
                    if expected.is_none_or(|cols| cols.len() == types.len()) =>
                {
                    return Ok(rows);
                }
                Message::NoData
                | Message::ParseComplete
                | Message::BindComplete
                | Message::CommandComplete(_)
                | Message::NoticeResponse(_) => {}
                Message::ErrorResponse(_) => return Err(ErrorCode::Conflict),
                Message::PortalSuspended => return Err(ErrorCode::Exhausted),
                _ => return Err(ErrorCode::Incompatible),
            }
        }
        Err(ErrorCode::Exhausted)
    }
}
