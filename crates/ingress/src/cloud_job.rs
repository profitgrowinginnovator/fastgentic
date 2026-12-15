//! Operator-bound scheduler dispatcher and private release smoke job.
use base64::{Engine, engine::general_purpose::URL_SAFE};
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{Request, Response, body::Incoming, server::conn::http1, service::service_fn};
use hyper_util::rt::{TokioIo, TokioTimer};
use reqwest::{Client, RequestBuilder, Url, redirect::Policy};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet, convert::Infallible, env, error::Error, process::Stdio, time::Duration,
};
use tokio::{net::TcpListener, process::Command, time::timeout};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const METADATA: &str =
    "http://metadata.google.internal/computeMetadata/v1/instance/service-accounts/default/";
fn field<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str().ok_or_else(|| format!("missing {k}").into())
}
fn audience(url: &str) -> Result<&str> {
    let parsed = Url::parse(url)?;
    let host = parsed.host_str().ok_or("missing service hostname")?;
    if !host.ends_with(".run.app") || url != format!("https://{host}") {
        return Err("invalid private service URL".into());
    }
    Ok(url)
}
async fn read(request: RequestBuilder, limit: usize) -> Result<Vec<u8>> {
    let mut response = request.send().await?;
    if !response.status().is_success() {
        return Err(format!("service returned HTTP {}", response.status()).into());
    }
    let mut bytes = Vec::new();
    while let Some(part) = response.chunk().await? {
        if bytes.len() + part.len() > limit {
            return Err("oversized service response".into());
        }
        bytes.extend_from_slice(&part);
    }
    Ok(bytes)
}
fn ready_ids(output: &[u8]) -> Result<Vec<&str>> {
    let rows = std::str::from_utf8(output)?.lines().collect::<Vec<_>>();
    let mut seen = BTreeSet::new();
    for id in &rows {
        if rows.len() > 4
            || !seen.insert(*id)
            || !(1..=160).contains(&id.len())
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        {
            return Err("invalid ready result".into());
        }
    }
    Ok(rows)
}
fn gateway_bearer(path: std::ffi::OsString) -> Result<String> {
    use std::io::Read;
    let mut value = String::new();
    std::fs::File::open(path)?
        .take(8193)
        .read_to_string(&mut value)?;
    if !(16..=8192).contains(&value.len()) || !value.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err("invalid gateway bearer secret file".into());
    }
    Ok(value)
}

struct Job {
    api: Client,
    metadata: Client,
}
impl Job {
    fn new() -> Result<Self> {
        #[allow(deprecated)] // Match the qualified Fastgentic TLS provider.
        let _ = rustls::crypto::ring::default_provider().install_default();
        Ok(Self {
            api: Client::builder()
                .https_only(true)
                .redirect(Policy::none())
                .timeout(Duration::from_secs(185))
                .build()?,
            metadata: Client::builder()
                .no_proxy()
                .redirect(Policy::none())
                .timeout(Duration::from_secs(3))
                .build()?,
        })
    }
    async fn token(&self, aud: &str) -> Result<String> {
        let token = read(
            self.metadata
                .get(Url::parse_with_params(
                    &format!("{METADATA}identity"),
                    [("audience", aud)],
                )?)
                .header("Metadata-Flavor", "Google"),
            16384,
        )
        .await?;
        if token.is_empty() || !token.iter().all(|b| b.is_ascii_graphic()) {
            return Err("invalid identity token".into());
        }
        Ok(String::from_utf8(token)?)
    }
    async fn call(&self, url: &str, aud: &str, path: &str, body: Value) -> Result<Value> {
        let token = self.token(audience(aud)?).await?;
        let request_digest = hex::encode(Sha256::digest(serde_json::to_vec(&body)?));
        let file = std::env::var_os("FASTGENTIC_GATEWAY_BEARER_FILE")
            .ok_or("configure the gateway bearer secret file")?;
        let credential = gateway_bearer(file)?;
        let mut request = self
            .api
            .post(format!("{}{path}", audience(url)?))
            .header("X-Serverless-Authorization", format!("Bearer {token}"))
            .bearer_auth(credential)
            .header("idempotency-key", format!("cloud-job-{request_digest}"))
            .json(&body);
        if let Ok(identity) = std::env::var("FASTGENTIC_GATEWAY_IDENTITY") {
            request = request.header("Fastgentic-Identity", identity);
        }
        Ok(serde_json::from_slice(&read(request, 65536).await?)?)
    }
    async fn tick(&self, url: &str) -> Result<usize> {
        let raw = timeout(
            Duration::from_secs(10),
            Command::new("psql")
                .kill_on_drop(true)
                .stdin(Stdio::null())
                .args([
                    "-XAtqw",
                    "-v",
                    "ON_ERROR_STOP=1",
                    "-c",
                    "SELECT id FROM fg_dispatch.ready ORDER BY sequence LIMIT 4",
                ])
                .env("PGSSLMODE", "verify-full")
                .env("PGCONNECT_TIMEOUT", "5")
                .env(
                    "PGOPTIONS",
                    "-c statement_timeout=5000 -c default_transaction_read_only=on",
                )
                .output(),
        )
        .await??;
        if !raw.status.success() || raw.stdout.len() > 648 {
            return Err("ready query rejected".into());
        }
        let rows = ready_ids(&raw.stdout)?;
        for id in &rows {
            let result = self
                .call(url, url, "/resume", json!({"execution":id}))
                .await?;
            if result["execution"] != *id
                || !matches!(
                    result["status"].as_str(),
                    Some("runnable" | "waiting" | "completed" | "failed" | "cancelled")
                )
            {
                return Err("invalid resume receipt".into());
            }
        }
        Ok(rows.len())
    }
    async fn handle(
        &self,
        url: &str,
        req: Request<Incoming>,
    ) -> std::result::Result<Response<Full<Bytes>>, Infallible> {
        let (status, body) = if req.method() != "POST" || req.uri().path() != "/tick" {
            (404, json!({}))
        } else if req.headers().contains_key("transfer-encoding")
            || req
                .headers()
                .get("content-length")
                .is_some_and(|v| v != "0")
            || !matches!(
                timeout(
                    Duration::from_secs(3),
                    Limited::new(req.into_body(), 0).collect()
                )
                .await,
                Ok(Ok(_))
            )
        {
            (400, json!({}))
        } else {
            match self.tick(url).await {
                Ok(n) => (200, json!({"dispatched":n})),
                Err(_) => (503, json!({"error":"tick incomplete"})),
            }
        };
        Ok(Response::builder()
            .status(status)
            .header("content-type", "application/json")
            .body(Full::new(Bytes::from(body.to_string())))
            .unwrap())
    }
    async fn smoke(&self) -> Result<()> {
        let spec = env::var("FASTGENTIC_SMOKE")?;
        if spec.len() > 90000 {
            return Err("oversized smoke request".into());
        }
        let payload: Value = serde_json::from_slice(&URL_SAFE.decode(spec)?)?;
        let resource = env::var("FASTGENTIC_SERVICE_RESOURCE")?;
        let parts = resource.split('/').collect::<Vec<_>>();
        if parts.len() != 6
            || parts[0] != "projects"
            || parts[2] != "locations"
            || parts[4] != "services"
            || [&parts[1], &parts[3], &parts[5]].iter().any(|s| {
                s.is_empty()
                    || !s
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            })
        {
            return Err("invalid service resource".into());
        }
        let access: Value = serde_json::from_slice(
            &read(
                self.metadata
                    .get(format!("{METADATA}token"))
                    .header("Metadata-Flavor", "Google"),
                16384,
            )
            .await?,
        )?;
        let live: Value = serde_json::from_slice(
            &read(
                self.api
                    .get(format!("https://run.googleapis.com/v2/{resource}"))
                    .bearer_auth(field(&access, "access_token")?),
                65536,
            )
            .await?,
        )?;
        let aud = audience(field(&payload, "audience")?)?;
        let url = audience(field(&payload, "url")?)?;
        let urls = |s: &str| {
            live["uri"] == s
                || live["urls"]
                    .as_array()
                    .is_some_and(|v| v.iter().any(|u| u == s))
        };
        if !urls(aud)
            || !(urls(url)
                || live["trafficStatuses"]
                    .as_array()
                    .is_some_and(|rows| rows.iter().any(|r| r["uri"] == url)))
        {
            return Err("endpoint differs from bound service".into());
        }
        let smoke = &payload["smoke"];
        let capability = field(smoke, "capability")?;
        if capability.is_empty()
            || !capability
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Err("invalid smoke capability".into());
        }
        let result = self
            .call(
                url,
                aud,
                &format!("/invoke/{capability}"),
                smoke["input"].clone(),
            )
            .await?;
        if result["status"] != "completed"
            || serde_json::from_str::<Value>(field(&result, "output_json")?)? != smoke["expected"]
        {
            return Err("private invocation did not match expectation".into());
        }
        println!(
            "Private invocation verified {capability} {}",
            field(&result, "execution")?
        );
        Ok(())
    }
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let job = Job::new()?;
    match env::args().nth(1).as_deref() {
        Some("smoke") => job.smoke().await,
        Some("dispatcher") => {
            let url = env::var("FASTGENTIC_SERVICE_URL")?;
            audience(&url)?;
            let port = env::var("PORT")
                .unwrap_or_else(|_| "8080".into())
                .parse::<u16>()?;
            let listener = TcpListener::bind((std::net::Ipv4Addr::UNSPECIFIED, port)).await?;
            loop {
                let (socket, _) = listener.accept().await?;
                let _ = http1::Builder::new()
                    .keep_alive(false)
                    .timer(TokioTimer::new())
                    .header_read_timeout(Duration::from_secs(10))
                    .serve_connection(TokioIo::new(socket), service_fn(|r| job.handle(&url, r)))
                    .await;
            }
        }
        _ => Err("expected dispatcher or smoke".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatcher_validates_the_entire_ready_batch_before_resuming() {
        assert!(ready_ids(b"").unwrap().is_empty());
        assert_eq!(ready_ids(b"a-1\nb_2\n").unwrap(), ["a-1", "b_2"]);
        for invalid in [
            b"a\na".as_slice(),
            b"a\nb\nc\nd\ne",
            b"a\n\nb",
            b"a/b",
            &[0xff],
            &[b'x'; 161],
        ] {
            assert!(ready_ids(invalid).is_err());
        }
    }

    #[test]
    fn smoke_audience_requires_a_cloud_run_https_origin() {
        assert!(audience("https://demo.run.app").is_ok());
        for invalid in [
            "http://demo.run.app",
            "https://demo.run.app:8888",
            "https://demo.run.app/path",
            "https://demo.run.app.example",
            "https://user@demo.run.app",
        ] {
            assert!(audience(invalid).is_err());
        }
    }
}
