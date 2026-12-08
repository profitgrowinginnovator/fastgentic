//! Qualification only. Observe PostgreSQL SSL negotiation without transmitting a credential.
wit_bindgen::generate!({path:"../../wit/runtime",world:"application-component"});
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
use std::io::{Read, Write};
use std::net::TcpStream;

const ENDPOINT: &str = "127.0.0.1:49370";

fn negotiate() -> std::io::Result<u8> {
    let mut conn = TcpStream::connect(ENDPOINT)?;
    // PostgreSQL SSLRequest: length 8 and the network-order code 80877103.
    conn.write_all(&[0, 0, 0, 8, 4, 210, 22, 47])?;
    let mut reply = [0];
    conn.read_exact(&mut reply)?;
    #[cfg(feature = "guest-tls")]
    if reply[0] == b'S' {
        use rustls::pki_types::{CertificateDer, ServerName};
        use rustls::{ClientConfig, ClientConnection, RootCertStore};
        use std::io::Error;
        use std::sync::Arc;
        let mut roots = RootCertStore::empty();
        roots
            .add(CertificateDer::from(std::fs::read("/trust/db.der")?))
            .map_err(Error::other)?;
        let cfg = ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let mut tls = ClientConnection::new(
            Arc::new(cfg),
            ServerName::try_from("localhost").map_err(Error::other)?,
        )
        .map_err(Error::other)?;
        while tls.is_handshaking() {
            tls.complete_io(&mut conn)?;
        }
    }
    Ok(reply[0])
}

struct Probe;
impl exports::fastgentic::runtime::application::Guest for Probe {
    fn describe() -> Vec<u8> {
        br#"{"qualification":"postgres-ssl-request"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        Self::describe()
    }
    async fn step(ctx: Context, input: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        if input == br#""visible""# {
            let visible = ctx
                .scopes
                .iter()
                .any(|s| s == "tcp:connect:127.0.0.1:49370");
            return StepResult::Completed(visible.to_string().into_bytes());
        }
        if input == br#""credential""# {
            let mounted = std::fs::read("/binding/marker").is_ok_and(|v| v == b"probe");
            return StepResult::Completed(mounted.to_string().into_bytes());
        }
        if let Some(port) = std::str::from_utf8(&input).ok().and_then(|s| {
            s.strip_prefix("\"port-")?
                .strip_suffix('"')?
                .parse::<u16>()
                .ok()
        }) {
            let reached = TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port)).is_ok();
            return StepResult::Completed(reached.to_string().into_bytes());
        }
        if input == br#""forward""# {
            return fastgentic::runtime::host::dispatch(
                "invoke:other".into(),
                "other".into(),
                "local.sql@1".into(),
                b"{}".to_vec(),
                "transport-isolation".into(),
            )
            .await;
        }
        match negotiate() {
            #[cfg(feature = "guest-tls")]
            Ok(b'S') => StepResult::Completed(br#"{"postgres_tls_verified":true}"#.to_vec()),
            #[cfg(not(feature = "guest-tls"))]
            Ok(b'S') => StepResult::Completed(br#"{"postgres_ssl_response":"S"}"#.to_vec()),
            Ok(_) => StepResult::Failed(Failure {
                code: ErrorCode::Incompatible,
                retryable: false,
            }),
            Err(e) => {
                let endpoint_granted = ctx
                    .scopes
                    .iter()
                    .any(|s| s == "tcp:connect:127.0.0.1:49370");
                eprintln!(
                    "PostgreSQL SSLRequest failed ({:?}), endpoint grant {endpoint_granted}",
                    e.kind()
                );
                StepResult::Failed(Failure {
                    code: if endpoint_granted {
                        ErrorCode::Unavailable
                    } else {
                        ErrorCode::Denied
                    },
                    retryable: false,
                })
            }
        }
    }
}
export!(Probe);
fn main() {}
