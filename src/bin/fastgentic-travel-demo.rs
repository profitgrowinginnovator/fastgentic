//! Ordinary native artifact for the existing synthetic Travel Operations Centre.
//! Platform preparation/supervision stays in the generic demo CLI.
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{Request, Response, body::Incoming, server::conn::http1, service::service_fn};
use hyper_util::rt::{TokioIo, TokioTimer};
use rusqlite::{Connection, params};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    convert::Infallible,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Stdio,
    rc::Rc,
    time::Duration,
};
use tokio::{process::Command, sync::Mutex};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
#[derive(Deserialize)]
struct Launch {
    schema_version: u32,
    session: PathBuf,
    assets: PathBuf,
    config: PathBuf,
    ports: BTreeMap<String, u16>,
    service: String,
    ready_file: PathBuf,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
enum Config {
    Supplier { role: String },
    Centre { web: String },
}
fn read(path: impl AsRef<Path>) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str().ok_or_else(|| format!("missing {k}").into())
}
fn write(path: impl AsRef<Path>, value: &Value) -> Result<()> {
    let path = path.as_ref();
    let mut file = tempfile::NamedTempFile::new_in(path.parent().ok_or("invalid output")?)?;
    file.write_all(&serde_json::to_vec(value)?)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
fn sha(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
const EMBEDDING_DIGEST: &str = "1b226e2802dbb772b5fc32a58f103ca1804ef7501331012de126ab22f67475ef";

fn policy_citation_matches(value: &Value, policy: &str) -> bool {
    let citation = &value["citation"];
    citation["id"] == "travel-fares"
        && citation["version"] == 1
        && citation["embedding"] == EMBEDDING_DIGEST
        && citation["text"] == policy
}

fn policy_write_completed(value: &Value) -> bool {
    // Infrastructure-only host calls return their contract output directly.
    // They do not return the durable application execution envelope.
    *value == json!({"id":"travel-fares","version":1})
}
fn relative(s: &str) -> Result<&Path> {
    if s.is_empty()
        || s.split('/').any(|p| p.is_empty() || p == "." || p == "..")
        || s.contains(['\\', ':'])
    {
        return Err("unsafe relative configuration path".into());
    }
    Ok(Path::new(s))
}
struct Host {
    work: PathBuf,
    host: PathBuf,
    token: String,
    a2a_port: u16,
}
impl Host {
    async fn call(
        &self,
        op: &str,
        profile: &str,
        actor: &str,
        args: &[&str],
        input: Option<&Value>,
    ) -> Result<Value> {
        let mut command = Command::new(&self.host);
        command
            .arg(op)
            .arg(self.work.join(format!("{profile}.json")))
            .arg(actor)
            .args(args)
            .env("RAYON_NUM_THREADS", "4")
            .stdin(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut file = None;
        if let Some(input) = input {
            let mut tmp = tempfile::NamedTempFile::new_in(&self.work)?;
            tmp.write_all(&serde_json::to_vec(input)?)?;
            command.arg(tmp.path());
            file = Some(tmp);
        }
        let result = tokio::time::timeout(Duration::from_secs(220), command.output()).await??;
        drop(file);
        if !result.status.success() {
            return Err(format!(
                "signed worker operation rejected: {}",
                String::from_utf8_lossy(&result.stderr[result.stderr.len().saturating_sub(1024)..])
            )
            .into());
        }
        if result.stdout.len() > 4 * 1024 * 1024 {
            return Err("worker response exceeded budget".into());
        }
        Ok(serde_json::from_slice(&result.stdout)?)
    }
    async fn history(&self, query: Value) -> Result<Value> {
        self.call(
            "run",
            "history",
            "api",
            &["history", "local.execution-history@1"],
            Some(&query),
        )
        .await
    }
    async fn snapshot(&self, id: &str) -> Result<Value> {
        Ok(self.history(json!({"op":"observe","execution":id})).await?["snapshot"].clone())
    }
    async fn a2a(&self, method: &str, params: Value) -> Result<Value> {
        let input = json!({"listen":format!("127.0.0.1:{}",self.a2a_port)});
        let invoke = self.call(
            "run",
            if method == "SendMessage" {
                "execute"
            } else {
                "read"
            },
            "api",
            &["a2a", "adapter.a2a@1"],
            Some(&input),
        );
        let exchange = async {
            let client = reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(200))
                .build()?;
            for _ in 0..250 {
                match client
                    .post(format!("http://127.0.0.1:{}/rpc", self.a2a_port))
                    .header("A2A-Version", "1.0")
                    .bearer_auth(&self.token)
                    .json(&json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}))
                    .send()
                    .await
                {
                    Ok(response) => {
                        let value: Value = response.error_for_status()?.json().await?;
                        if !value["error"].is_null() {
                            return Err("signed A2A operation rejected".into());
                        }
                        return Ok(value["result"].clone());
                    }
                    Err(error) if error.is_connect() => {
                        tokio::time::sleep(Duration::from_millis(100)).await
                    }
                    Err(error) => return Err(error.into()),
                }
            }
            Err::<Value, Box<dyn std::error::Error + Send + Sync>>(
                "signed A2A listener readiness timed out".into(),
            )
        };
        let (_, result) = tokio::try_join!(invoke, exchange)?;
        Ok(result)
    }
    async fn page(&self, task: &str, snapshot: &Value, effects: bool) -> Result<Vec<Value>> {
        let mut items = vec![];
        let mut after = Value::Null;
        for _ in 0..if effects { 16 } else { 64 } {
            let page=self.history(json!({"op":if effects{"inspect_effects"}else{"observe"},"execution":task,"after":after})).await?;
            if page["reset"] == true || effects && page["revision"] != snapshot["revision"] {
                return Err("execution history changed; refresh".into());
            }
            items.extend(
                page[if effects { "effects" } else { "events" }]
                    .as_array()
                    .ok_or("invalid history page")?
                    .iter()
                    .cloned(),
            );
            if page["more"] != true {
                return Ok(items);
            }
            after = if effects {
                items.last().ok_or("empty continuation page")?["id"].clone()
            } else {
                page["cursor"].clone()
            };
        }
        Err("history pagination exceeded budget".into())
    }
}
struct Centre {
    host: Host,
    definition: Value,
    digest: String,
    web: PathBuf,
    transitions: Mutex<Vec<Value>>,
    gate: Mutex<()>,
}
impl Centre {
    async fn operate(&self, path: &str, body: Value) -> Result<Value> {
        let bookmark = self.host.work.join("browser-case.json");
        let mut saved = if bookmark.try_exists()? {
            read(&bookmark)?
        } else {
            Value::Null
        };
        if path == "/api/revision" {
            return if saved.is_null() {
                Ok(json!({"task":null}))
            } else {
                Ok(
                    json!({"task":saved["task"],"revision":self.host.snapshot(text(&saved,"task")?).await?["revision"]}),
                )
            };
        }
        if path == "/api/open" {
            if !saved.is_null()
                && self.host.snapshot(text(&saved, "task")?).await?["status"] != "completed"
            {
                return Err("case still open".into());
            }
            let message = text(&body, "message")?;
            if message.is_empty() || message.len() > 500 {
                return Err("traveller request must contain 1–500 bytes".into());
            }
            let mut nonce = [0; 6];
            getrandom::fill(&mut nonce)?;
            let id = format!(
                "{}{}",
                if body["preset"] == "sold" {
                    "SOLD"
                } else {
                    "TR"
                },
                hex::encode(nonce)
            );
            let task=self.host.a2a("SendMessage",json!({"configuration":{"returnImmediately":true},"message":{"messageId":id,"role":"ROLE_USER","parts":[{"text":message}]}})).await?;
            saved = json!({"case":id,"task":task["task"]["id"]});
            if !saved["task"].is_string() {
                return Err("A2A response lacks task".into());
            }
            write(&bookmark, &saved)?;
            self.transitions.lock().await.clear();
        }
        if saved.is_null() {
            return Ok(json!({"case":null}));
        }
        let task = text(&saved, "task")?;
        if path == "/api/respond" {
            let role = text(&body, "role")?;
            let step = self.definition["steps"]
                .as_array()
                .ok_or("missing flow steps")?
                .iter()
                .find(|s| s["subscription"] == body["subscription"])
                .ok_or("unknown subscription")?;
            if !["traveller", "manager", "specialist"].contains(&role)
                || body["task"] != task
                || body["revision"]
                    .as_u64()
                    .is_none_or(|n| n > 9007199254740991)
                || !step["choices"]
                    .as_array()
                    .is_some_and(|v| v.contains(&body["choice"]))
            {
                return Err("invalid scoped response".into());
            }
            let revision = body["revision"].to_string();
            let event = format!("{task}-web-{revision}-{role}");
            self.host
                .call(
                    "deliver",
                    "execute",
                    role,
                    &[task, &revision, text(&body, "subscription")?, &event],
                    Some(&json!({"choice":body["choice"]})),
                )
                .await?;
        }
        let mut snapshot = self.host.snapshot(task).await?;
        for _ in 0..24 {
            let entry = json!({"task":task,"revision":snapshot["revision"],"status":snapshot["status"],"subscription":snapshot["subscription"]});
            let mut transitions = self.transitions.lock().await;
            if transitions.last() != Some(&entry) {
                transitions.push(entry);
                if transitions.len() > 64 {
                    transitions.remove(0);
                }
            }
            drop(transitions);
            if snapshot["status"] != "runnable" {
                break;
            }
            snapshot = self
                .host
                .call("resume", "execute", "api", &[task], None)
                .await?;
        }
        if snapshot["status"] == "runnable" {
            return Err("transition budget exceeded".into());
        }
        let external = self.host.a2a("GetTask", json!({"id":task})).await?;
        let events = self.host.page(task, &snapshot, false).await?;
        let mut effects = self.host.page(task, &snapshot, true).await?;
        let receipt = self
            .host
            .call(
                "run",
                "execute",
                "api",
                &["view_itinerary", "travel.view_itinerary@1"],
                Some(&json!({"case_id":saved["case"]})),
            )
            .await?;
        let mut record: Value = serde_json::from_str(text(&receipt, "output_json")?)?;
        for key in ["offers", "policy", "history"] {
            record[key] = serde_json::from_str(text(&record, key)?)?;
        }
        for effect in &mut effects {
            verified_input(effect, &record)?;
        }
        Ok(
            json!({"case":record,"task":task,"protocol":external["status"]["state"],"execution":{"status":snapshot["status"],"revision":snapshot["revision"],"subscription":snapshot["subscription"]},"effects":effects,"events":events,"definition":self.definition,"digest":self.digest}),
        )
    }
}
fn verified_input(effect: &mut Value, record: &Value) -> Result<()> {
    let digest = effect
        .as_object_mut()
        .ok_or("invalid effect metadata")?
        .remove("input_digest");
    let Some(digest) = digest else { return Ok(()) };
    let target = text(effect, "target")?.to_owned();
    let method = text(effect, "id")?
        .split(':')
        .next_back()
        .ok_or("invalid effect ID")?;
    let args = if method == "book_option" {
        record["offers"]
            .as_array()
            .ok_or("missing offers")?
            .iter()
            .map(|o| json!({"case_id":record["case_id"],"option":o["option"]}))
            .collect::<Vec<_>>()
    } else if ["flight_status", "search_alternatives"].contains(&method) {
        vec![json!({"flight":record["original_flight"]})]
    } else {
        vec![]
    };
    let candidates = if target == "policies" {
        vec![json!({"op":"search","query":"replacement fare rail manager approval threshold"})]
    } else if ["research_supplier", "booking_supplier"].contains(&target.as_str()) {
        args.into_iter()
            .map(|a| json!({"method":"tools/call","params":{"name":method,"arguments":a}}))
            .collect()
    } else {
        vec![]
    };
    for candidate in candidates {
        let bytes = serde_json::to_vec(&candidate)?;
        let expected = sha(&serde_json::to_vec(&json!([
            target,
            if target == "policies" {
                "travel.policies@1"
            } else {
                "local.mcp-client@1"
            },
            bytes
        ]))?);
        if digest == expected {
            effect["input"] = candidate;
            break;
        }
    }
    Ok(())
}
struct Supplier {
    role: String,
    bearer: [u8; 32],
    sold_out: bool,
    db: Option<Connection>,
}
impl Supplier {
    fn rpc(&self, request: &Value) -> Result<Value> {
        let method = text(request, "method")?;
        let result = match method {
            "initialize" => {
                json!({"protocolVersion":"2025-11-25","capabilities":{"tools":{}},"serverInfo":{"name":"synthetic-travel","version":"1"}})
            }
            "notifications/initialized" => return Ok(Value::Null),
            "tools/list" => {
                json!({"tools":if self.role=="research"{vec![json!({"name":"flight_status","inputSchema":{"type":"object"}}),json!({"name":"search_alternatives","inputSchema":{"type":"object"}})]}else{vec![json!({"name":"book_option","inputSchema":{"type":"object"}}),json!({"name":"lookup_booking","inputSchema":{"type":"object"}})]}})
            }
            "tools/call" => {
                let parameters = &request["params"];
                let name = text(parameters, "name")?;
                let args = &parameters["arguments"];
                let result = self.tool(name, args);
                match result {
                    Ok(data) => {
                        json!({"structuredContent":data,"content":[{"type":"text","text":data.to_string()}]})
                    }
                    Err(_) => {
                        json!({"isError":true,"content":[{"type":"text","text":"The synthetic supplier rejected this operation; inspect the approved case and ledger."}]})
                    }
                }
            }
            _ => return Err("unsupported MCP method".into()),
        };
        Ok(json!({"jsonrpc":"2.0","id":request["id"],"result":result}))
    }
    fn tool(&self, name: &str, args: &Value) -> Result<Value> {
        if self.role == "research" {
            let flight = text(args, "flight")?;
            if !["FG101", "FG216"].contains(&flight) {
                return Err("unsupported synthetic flight".into());
            }
            return match name {
                "flight_status" => Ok(
                    json!({"flight":flight,"origin":if flight=="FG216"{"Amsterdam"}else{"Edinburgh"},"destination":"London","status":"cancelled"}),
                ),
                "search_alternatives" => Ok(
                    json!({"offers":[{"option":"train-1840","mode":"train","departure":"18:40","arrival":"21:05","fare_gbp":145,"currency":"GBP"},{"option":"flight-1930","mode":"flight","departure":"19:30","arrival":"20:50","fare_gbp":385,"currency":"GBP"}]}),
                ),
                _ => Err("unknown research tool".into()),
            };
        }
        let case = text(args, "case_id")?;
        if case.is_empty() || case.len() > 40 || !case.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err("invalid case ID".into());
        }
        let db = self.db.as_ref().ok_or("booking ledger missing")?;
        if name == "lookup_booking" {
            let option: String =
                db.query_row("SELECT option FROM bookings WHERE case_id=?", [case], |r| {
                    r.get(0)
                })?;
            return Ok(json!({"case_id":case,"option":option,"reference":format!("DEMO-{case}")}));
        }
        if name != "book_option" {
            return Err("unknown booking tool".into());
        }
        let option = text(args, "option")?;
        if !["train-1840", "flight-1930"].contains(&option) {
            return Err("unknown synthetic alternative".into());
        }
        db.execute_batch("BEGIN IMMEDIATE")?;
        let booked = (|| -> Result<()> {
            use rusqlite::OptionalExtension;
            let previous: Option<String> = db
                .query_row("SELECT option FROM bookings WHERE case_id=?", [case], |r| {
                    r.get(0)
                })
                .optional()?;
            if let Some(previous) = previous {
                if previous != option {
                    return Err("case already booked with another option".into());
                }
            } else {
                if self.sold_out && case.starts_with("SOLD") && option == "flight-1930" {
                    return Err("synthetic option sold out".into());
                }
                db.execute("INSERT INTO bookings VALUES(?,?)", params![case, option])?;
            }
            Ok(())
        })();
        match booked {
            Ok(()) => db.execute_batch("COMMIT")?,
            Err(error) => {
                db.execute_batch("ROLLBACK")?;
                return Err(error);
            }
        }
        Ok(json!({"case_id":case,"option":option,"reference":format!("DEMO-{case}")}))
    }
}
fn response(status: u16, mime: &str, bytes: Vec<u8>) -> Response<Full<Bytes>> {
    Response::builder()
        .status(status)
        .header("content-type", mime)
        .header("cache-control", "no-store")
        .header("x-content-type-options", "nosniff")
        .header(
            "content-security-policy",
            "default-src 'self'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'",
        )
        .body(Full::new(Bytes::from(bytes)))
        .unwrap()
}
fn json_response(status: u16, value: Value) -> Response<Full<Bytes>> {
    response(status, "application/json", value.to_string().into_bytes())
}
enum Site {
    Supplier(Supplier),
    Centre(Box<Centre>),
}
async fn handle(
    site: &Site,
    authority: &str,
    request: Request<Incoming>,
) -> Result<Response<Full<Bytes>>> {
    if request.headers().get("host").and_then(|h| h.to_str().ok()) != Some(authority)
        || request
            .headers()
            .get("sec-fetch-site")
            .is_some_and(|h| h == "cross-site")
    {
        return Ok(json_response(403, json!({})));
    }
    let path = request.uri().path().to_owned();
    let post = request.method() == hyper::Method::POST;
    if let Site::Centre(centre) = site {
        if request.method() == hyper::Method::GET {
            let asset = match path.as_str() {
                "/" => Some(("index.html", "text/html")),
                "/app.js" => Some(("app.js", "text/javascript")),
                "/centre.css" => Some(("centre.css", "text/css")),
                _ => None,
            };
            if let Some((file, mime)) = asset {
                return Ok(response(200, mime, fs::read(centre.web.join(file))?));
            }
            if path == "/api/activity" {
                return Ok(json_response(
                    200,
                    json!({"transitions":*centre.transitions.lock().await}),
                ));
            }
            if !["/api/revision", "/api/case"].contains(&path.as_str()) {
                return Ok(json_response(404, json!({})));
            }
        } else if post {
            if request
                .headers()
                .get("origin")
                .and_then(|h| h.to_str().ok())
                != Some(&format!("http://{authority}"))
            {
                return Ok(json_response(403, json!({})));
            }
            if !["/api/open", "/api/respond"].contains(&path.as_str()) {
                return Ok(json_response(404, json!({})));
            }
        } else {
            return Ok(json_response(405, json!({})));
        }
    }
    if let Site::Supplier(supplier) = site {
        if path != "/mcp" || !post || request.headers().contains_key("origin") {
            return Ok(json_response(403, json!({})));
        }
        let credential = Sha256::digest(
            request
                .headers()
                .get("authorization")
                .map(|h| h.as_bytes())
                .unwrap_or_default(),
        );
        if credential
            .iter()
            .zip(supplier.bearer)
            .fold(0u8, |difference, (a, b)| difference | (a ^ b))
            != 0
        {
            return Ok(json_response(403, json!({})));
        }
    }
    let body = if post {
        let size = request
            .headers()
            .get("content-length")
            .and_then(|n| n.to_str().ok())
            .and_then(|n| n.parse::<usize>().ok());
        if !size.is_some_and(|n| n > 0 && n <= 8192)
            || request
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .is_none_or(|s| s.split(';').next() != Some("application/json"))
        {
            return Ok(json_response(400, json!({})));
        }
        let data = tokio::time::timeout(
            Duration::from_secs(10),
            Limited::new(request.into_body(), 8192).collect(),
        )
        .await??
        .to_bytes();
        serde_json::from_slice(&data)?
    } else {
        json!({})
    };
    match site {
        Site::Supplier(supplier) => {
            let value = supplier.rpc(&body)?;
            Ok(json_response(
                if value.is_null() { 202 } else { 200 },
                value,
            ))
        }
        Site::Centre(centre) => {
            // Revision polling is a signed read-only observation. It must not hold
            // the mutation gate while a participant submits an approval.
            if path == "/api/revision" {
                return Ok(json_response(200, centre.operate(&path, body).await?));
            }
            let Ok(_gate) = centre.gate.try_lock() else {
                return Ok(json_response(
                    409,
                    json!({"error":"A case operation is in progress. Refresh after it finishes."}),
                ));
            };
            match centre.operate(&path, body).await {
                Ok(value) => Ok(json_response(200, value)),
                Err(error) => {
                    eprintln!("private centre operation rejected: {error}");
                    Ok(json_response(
                        409,
                        json!({"error":"The worker could not complete this request. Check your role and refresh the case before retrying."}),
                    ))
                }
            }
        }
    }
}
async fn run() -> Result<()> {
    #[allow(deprecated)] // Match the qualified workspace TLS provider.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let args = std::env::args_os().collect::<Vec<_>>();
    if args.len() != 3 || args[1] != "demo-service" {
        return Err("Expected demo-service PRIVATE_LAUNCH_DESCRIPTOR".into());
    }
    let launch: Launch = serde_json::from_slice(&fs::read(&args[2])?)?;
    if launch.schema_version != 1 {
        return Err("unsupported launch descriptor".into());
    }
    let config: Config = serde_json::from_slice(&fs::read(&launch.config)?)?;
    let workspace = launch.session.join("workspace");
    let session = read(workspace.join("session.json"))?;
    let work = workspace.join(relative(text(&session, "directory")?)?);
    let port = *launch
        .ports
        .get(&launch.service)
        .ok_or("missing service port")?;
    let site = match config {
        Config::Supplier { role } => {
            if !["research", "booking"].contains(&role.as_str()) {
                return Err("invalid supplier role".into());
            }
            let config = read(work.join(format!("{role}.json")))?;
            if config["role"] != role {
                return Err("supplier identity mismatch".into());
            }
            let bearer: [u8; 32] =
                Sha256::digest(format!("Bearer {}", text(&config, "bearer")?).as_bytes()).into();
            let db = if role == "booking" {
                let db = Connection::open(work.join("bookings.sqlite"))?;
                db.execute_batch("PRAGMA busy_timeout=5000; CREATE TABLE IF NOT EXISTS bookings(case_id TEXT PRIMARY KEY,option TEXT NOT NULL)")?;
                Some(db)
            } else {
                None
            };
            Site::Supplier(Supplier {
                role,
                bearer,
                sold_out: config["simulate_sold_out"] == true,
                db,
            })
        }
        Config::Centre { web } => {
            let host = Host {
                work: work.clone(),
                host: launch.assets.join("libexec/fastgentic/fastgentic-host"),
                token: text(&session, "token")?.into(),
                a2a_port: *launch.ports.get("p49315").ok_or("A2A port missing")?,
            };
            let deployment = read(work.join("execute.json"))?;
            let route = &deployment["routes"]["itinerary"];
            let digest = sha(&fs::read(text(route, "component")?)?);
            // Export uses the public CLI's signed inspect path, not raw WASM parsing.
            let temporary = tempfile::tempdir_in(&work)?;
            let output = temporary.path().join("definition.json");
            let trust = temporary.path().join("trust.json");
            write(&trust, &deployment["trust_roots"])?;
            let result = Command::new(launch.assets.join("bin/fastgentic"))
                .arg("export")
                .arg(text(route, "component")?)
                .arg("--release")
                .arg(text(route, "release")?)
                .arg("--trust")
                .arg(&trust)
                .arg("-o")
                .arg(&output)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .output()
                .await?;
            if !result.status.success() {
                return Err("signed travel definition export failed".into());
            }
            let definition = read(&output)?["capabilities"]["itinerary"]["config"].clone();
            fs::remove_file(output)?;
            {
                let had_marker = work.join("policy.ready").try_exists()?;
                let policy = fs::read_to_string(launch.assets.join("travel-fares.txt"))?;
                let read_policy = json!({"op":"read","id":"travel-fares","version":1});
                // A prior startup can finish the atomic index write before it
                // writes this readiness marker. Verify that existing document;
                // never overwrite it, reset its version, or invent readiness.
                let existing = host
                    .call(
                        "run",
                        "indexer",
                        "indexer",
                        &["policy-index", "local.policy-index@1"],
                        Some(&read_policy),
                    )
                    .await;
                let citation = match existing {
                    Ok(citation) => citation,
                    Err(error) if had_marker => {
                        return Err(format!("retained policy index could not be verified: {error}; restore the original case index from backup").into());
                    }
                    Err(_) => {
                        let receipt = host.call("run", "indexer", "indexer",
                            &["policy-index", "local.policy-index@1"],
                            Some(&json!({"op":"upsert","id":"travel-fares","expected":0,"access":"travel","text":policy.trim()}))).await?;
                        if !policy_write_completed(&receipt) {
                            return Err(
                                "pinned policy index write returned an unexpected receipt".into()
                            );
                        }
                        host.call(
                            "run",
                            "indexer",
                            "indexer",
                            &["policy-index", "local.policy-index@1"],
                            Some(&read_policy),
                        )
                        .await?
                    }
                };
                if !policy_citation_matches(&citation, policy.trim()) {
                    return Err("retained policy index does not match the pinned document, version and embedding model".into());
                }
                if !had_marker {
                    write(work.join("policy.ready"), &json!(true))?;
                }
            }
            Site::Centre(Box::new(Centre {
                host,
                definition,
                digest,
                web: launch.assets.join(relative(&web)?),
                transitions: Mutex::new(vec![]),
                gate: Mutex::new(()),
            }))
        }
    };
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    let authority = listener.local_addr()?.to_string();
    write(&launch.ready_file, &json!({"ready":true,"port":port}))?;
    let site = Rc::new(site);
    let slots = std::sync::Arc::new(tokio::sync::Semaphore::new(8));
    tokio::task::LocalSet::new()
        .run_until(async {
            let signal = tokio::signal::ctrl_c();
            tokio::pin!(signal);
            loop {
                let (socket, _) =
                    tokio::select! {_= &mut signal=>break,accepted=listener.accept()=>accepted?};
                let Ok(slot) = slots.clone().try_acquire_owned() else {
                    continue;
                };
                let site = site.clone();
                let authority = authority.clone();
                tokio::task::spawn_local(async move {
                    let _slot = slot;
                    let handler = service_fn(|request| async {
                        Ok::<_, Infallible>(
                            handle(&site, &authority, request)
                                .await
                                .unwrap_or_else(|_| {
                                    json_response(
                                        400,
                                        json!({"error":"Invalid or unavailable local operation"}),
                                    )
                                }),
                        )
                    });
                    let _ = http1::Builder::new()
                        .timer(TokioTimer::new())
                        .header_read_timeout(Duration::from_secs(10))
                        .max_headers(32)
                        .serve_connection(TokioIo::new(socket), handler)
                        .await;
                });
            }
            Ok::<(), Box<dyn std::error::Error + Send + Sync>>(())
        })
        .await
}
#[tokio::main(flavor = "current_thread")]
async fn main() {
    #[cfg(unix)]
    rustix::process::umask(rustix::fs::Mode::from_bits_truncate(0o077));
    if let Err(error) = run().await {
        eprintln!("travel demo: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_index_uses_the_direct_infrastructure_receipt() {
        assert!(policy_write_completed(
            &json!({"id":"travel-fares","version":1})
        ));
        assert!(!policy_write_completed(&json!({"status":"completed"})));
        assert!(!policy_write_completed(&json!({"id":"other","version":1})));
        assert!(!policy_write_completed(
            &json!({"id":"travel-fares","version":2})
        ));
    }

    #[test]
    fn recovered_index_requires_the_original_document_and_model() {
        let good = json!({"citation":{"id":"travel-fares","version":1,
            "embedding":EMBEDDING_DIGEST,"text":"pinned policy"}});
        assert!(policy_citation_matches(&good, "pinned policy"));
        for (field, wrong) in [
            ("id", json!("other")),
            ("version", json!(2)),
            ("embedding", json!("a".repeat(64))),
            ("text", json!("changed policy")),
        ] {
            let mut altered = good.clone();
            altered["citation"][field] = wrong;
            assert!(!policy_citation_matches(&altered, "pinned policy"));
        }
        assert!(!policy_citation_matches(&json!({}), "pinned policy"));
    }
}
