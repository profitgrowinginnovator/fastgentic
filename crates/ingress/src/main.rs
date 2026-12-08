//! Cloud Run HTTP ingress for one fixed operator-configured principal.
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{Request, Response, body::Incoming, server::conn::http1, service::service_fn};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    convert::Infallible,
    error::Error,
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{process::Command, time::timeout};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
struct Service {
    root: PathBuf,
    active: tempfile::TempDir,
    config: Value,
    public: Value,
}
fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str().ok_or_else(|| format!("missing {k}").into())
}
fn file(root: &Path, name: &str) -> Result<PathBuf> {
    let mut it = Path::new(name).components();
    if !matches!(it.next(), Some(Component::Normal(_))) || it.next().is_some() {
        return Err("invalid image filename".into());
    }
    Ok(root.join(name))
}
fn secret(path: &str) -> Result<&Path> {
    let rel = Path::new(
        path.strip_prefix("/secrets/")
            .ok_or("invalid secret path")?,
    );
    if rel.as_os_str().is_empty() || rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err("invalid secret path".into());
    }
    Ok(rel)
}
impl Service {
    fn prepare(root: PathBuf) -> Result<Self> {
        let read = |n| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(root.join(n))?)?) };
        let public = read("ingress.json")?;
        let config = read("deployment.json")?;
        let inventory = public["files"]
            .as_object()
            .ok_or("missing image inventory")?;
        for (n, v) in inventory {
            if hex::encode(Sha256::digest(fs::read(file(&root, n)?)?))
                != v.as_str().ok_or("invalid image hash")?
            {
                return Err("image payload digest mismatch".into());
            }
        }
        let active = tempfile::tempdir()?;
        for n in public["secret_paths"]
            .as_array()
            .ok_or("missing secret paths")?
        {
            let n = n.as_str().ok_or("invalid secret path")?;
            let dst = active.path().join("secrets").join(secret(n)?);
            let src = Path::new("/run/fastgentic-volumes")
                .join(hex::encode(Sha256::digest(n.as_bytes())))
                .join("value");
            let mut v = Vec::new();
            fs::File::open(src)?.take(65537).read_to_end(&mut v)?;
            if v.len() > 65536 {
                return Err("secret file exceeds limit".into());
            }
            fs::create_dir_all(dst.parent().ok_or("invalid secret path")?)?;
            let mut opts = fs::OpenOptions::new();
            opts.create_new(true).write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o400);
            }
            opts.open(dst)?.write_all(&v)?;
        }
        for n in ["deployment.json", "health-deployment.json"] {
            let mut cfg = read(n)?;
            for r in cfg["routes"]
                .as_object_mut()
                .ok_or("missing routes")?
                .values_mut()
            {
                for k in ["component", "release"] {
                    let name = text(r, k)?;
                    if !inventory.contains_key(name) {
                        return Err("unsigned image member".into());
                    }
                    r[k] = json!(file(&root, name)?);
                }
                if let Some(files) = r.get_mut("files").and_then(Value::as_array_mut) {
                    for f in files {
                        f["path"] = json!(
                            active
                                .path()
                                .join("secrets")
                                .join(secret(text(f, "path")?)?)
                        );
                    }
                }
            }
            fs::write(active.path().join(n), serde_json::to_vec(&cfg)?)?;
        }
        Ok(Self {
            root,
            active,
            config,
            public,
        })
    }
    fn host(&self, op: &str, deployment: &str, identity: &str) -> Command {
        let mut c = Command::new(self.root.join("fastgentic-host"));
        c.arg(op)
            .arg(self.active.path().join(deployment))
            .arg(identity)
            .stdin(Stdio::null())
            .kill_on_drop(true);
        c
    }
    async fn health(&self) -> bool {
        let store = &self.config["execution_store"];
        let check = async {
            let mut c = self.host("run", "health-deployment.json", text(store, "identity")?);
            c.arg(text(store, "route")?)
                .arg(text(store, "contract")?)
                .arg(self.root.join("health-request.json"));
            let out = timeout(Duration::from_secs(120), c.output()).await??;
            if !out.status.success() {
                return Ok::<_, Box<dyn Error>>(false);
            }
            let v: Value = serde_json::from_slice(&out.stdout)?;
            let h = &v["value"];
            Ok(v["type"] == "health"
                && h["ready"] == true
                && h["health"] == "healthy"
                && h["contract_version"] == 1
                && h["schema"] == 1)
        };
        check.await.unwrap_or(false)
    }
    async fn handle(&self, req: Request<Incoming>) -> Result<(u16, Value)> {
        let path = req.uri().path().to_owned();
        if req.uri().query().is_some() {
            return Ok((404, json!({})));
        }
        if req.method() == "GET" {
            return Ok(match path.as_str() {
                "/live" => (200, json!({"live":true})),
                "/health" => {
                    let ready = self.health().await;
                    (if ready { 200 } else { 503 }, json!({"ready":ready}))
                }
                _ => (404, json!({})),
            });
        }
        if req.method() != "POST" {
            return Ok((405, json!({})));
        }
        if req
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(';').next())
            .is_none_or(|t| !t.trim().eq_ignore_ascii_case("application/json"))
        {
            return Ok((415, json!({})));
        }
        let len = req
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0);
        if !(1..=65536).contains(&len) || req.headers().contains_key("transfer-encoding") {
            return Ok((413, json!({})));
        }
        let body = timeout(
            Duration::from_secs(10),
            Limited::new(req.into_body(), 65536).collect(),
        )
        .await?
        .map_err(|_| "invalid body")?
        .to_bytes();
        if body.len() != len {
            return Ok((400, json!({"error":"invalid request"})));
        }
        let payload: Value = serde_json::from_slice(&body)?;
        let identity = text(&self.public, "identity")?;
        let work = tempfile::tempdir_in(self.active.path())?;
        let mut cmd = if path == "/resume" {
            let id = text(&payload, "execution")?;
            if id.is_empty()
                || id.len() > 160
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            {
                return Err("invalid execution".into());
            }
            let mut c = self.host("resume", "deployment.json", identity);
            c.arg(id);
            c
        } else if let Some(r) = path
            .strip_prefix("/invoke/")
            .and_then(|alias| self.public["routes"].get(alias))
        {
            let file = work.path().join("input.json");
            fs::write(&file, body)?;
            let mut c = self.host("run", "deployment.json", identity);
            c.arg(r[0].as_str().ok_or("missing route")?)
                .arg(r[1].as_str().ok_or("missing contract")?)
                .arg(file);
            c
        } else {
            return Ok((404, json!({})));
        };
        match timeout(Duration::from_secs(180), cmd.output()).await {
            Err(_) => Ok((504, json!({"error":"execution deadline exceeded"}))),
            Ok(Ok(out)) if out.status.success() => Ok((200, serde_json::from_slice(&out.stdout)?)),
            _ => Ok((422, json!({"error":"invocation rejected"}))),
        }
    }
    async fn reply(
        &self,
        r: Request<Incoming>,
    ) -> std::result::Result<Response<Full<Bytes>>, Infallible> {
        let (status, v) = self
            .handle(r)
            .await
            .unwrap_or_else(|_| (400, json!({"error":"invalid request"})));
        Ok(Response::builder()
            .status(status)
            .header("content-type", "application/json")
            .body(Full::new(Bytes::from(v.to_string())))
            .expect("static response headers"))
    }
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let service = Service::prepare(std::env::current_dir()?)?;
    let port = std::env::var("PORT")
        .unwrap_or_else(|_| "8080".into())
        .parse::<u16>()?;
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::UNSPECIFIED, port)).await?;
    #[cfg(unix)]
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    loop {
        #[cfg(unix)]
        let (s, _) = tokio::select! {_=term.recv()=>break,v=listener.accept()=>v?};
        #[cfg(not(unix))]
        let (s, _) = listener.accept().await?;
        let _ = http1::Builder::new()
            .keep_alive(false)
            .max_buf_size(32768)
            .timer(TokioTimer::new())
            .header_read_timeout(Duration::from_secs(10))
            .serve_connection(TokioIo::new(s), service_fn(|r| service.reply(r)))
            .await;
    }
    Ok(())
}
