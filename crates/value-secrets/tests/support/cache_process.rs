//! Private-pipe qualification of two actual independent credential processes.
//! SQL is executed by the parent's existing signed worker/provider/journal.
use fastgentic_provider_contracts::{Scope, value_secrets::RuntimeGrant};
use fastgentic_value_secrets::{Error, Grant, Operation, VaultTransit, records::StoreBinding};
use serde_json::{Value, json};
use std::{io::Write, path::PathBuf, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    process::{Child, ChildStdin, ChildStdout},
};
use zeroize::Zeroizing;
const ACTOR: &str = "native-secret-service";

async fn line(reader: &mut (impl AsyncRead + Unpin)) -> std::io::Result<String> {
    let mut bytes = Vec::new();
    loop {
        let byte = reader.read_u8().await?;
        if byte == b'\n' {
            return String::from_utf8(bytes).map_err(std::io::Error::other);
        }
        if bytes.len() >= 32 * 1024 {
            return Err(std::io::Error::other(
                "private fixture frame exceeded bound",
            ));
        }
        bytes.push(byte);
    }
}
fn private(directory: &std::path::Path, name: &str, bytes: &[u8]) {
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(directory.join(name))
        .unwrap();
    file.write_all(bytes).unwrap();
}
pub struct Runtime {
    process: Child,
    input: ChildStdin,
    output: ChildStdout,
    _directory: tempfile::TempDir,
    name: String,
}
impl Runtime {
    pub fn new(scope: &Scope, name: &str, endpoint: &str, ca: &[u8], token: &str) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        private(
            directory.path(),
            "config.json",
            json!({"scope":scope,"name":name,"endpoint":endpoint,"cache_policy":{"schema_version":1,"capacity":2,"ttl_ms":5000,"max_stale_ms":0}})
                .to_string()
                .as_bytes(),
        );
        private(directory.path(), "ca.pem", ca);
        private(directory.path(), "token", token.as_bytes());
        let mut process = tokio::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "runtime_cache_process_child",
                "--ignored",
                "--nocapture",
                "--test-threads=1",
                "--color",
                "never",
            ])
            .env("FASTGENTIC_PRIVATE_CACHE_CHILD", directory.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        Self {
            input: process.stdin.take().unwrap(),
            output: process.stdout.take().unwrap(),
            process,
            _directory: directory,
            name: name.into(),
        }
    }
    pub async fn command<F, Fut>(&mut self, command: &str, mut dispatch: F) -> Value
    where
        F: FnMut(Value) -> Fut,
        Fut: std::future::Future<Output = Value>,
    {
        tokio::time::timeout(Duration::from_secs(45), async {
            self.input
                .write_all(format!("{command}\n").as_bytes())
                .await
                .unwrap();
            self.input.flush().await.unwrap();
            loop {
                let message = line(&mut self.output).await.unwrap();
                if let Some(request) = message.strip_prefix("FG_QUERY:") {
                    let request: Value = serde_json::from_str(request).unwrap();
                    let statements = request["statements"].as_array().unwrap();
                    assert_eq!(statements.len(), 1);
                    let query = &statements[0];
                    assert!(matches!(
                        query["statement"].as_str(),
                        Some("values_revision" | "values_get")
                    ));
                    assert_eq!(query["read_only"], true);
                    assert_eq!(query["parameters"], json!([self.name]));
                    let reply = dispatch(request).await;
                    let bytes = serde_json::to_vec(&reply).unwrap();
                    assert!(bytes.len() < 32 * 1024);
                    self.input.write_all(&bytes).await.unwrap();
                    self.input.write_all(b"\n").await.unwrap();
                    self.input.flush().await.unwrap();
                } else if let Some(result) = message.strip_prefix("FG_RESULT:") {
                    return serde_json::from_str(result).unwrap();
                }
            }
        })
        .await
        .expect("private credential process deadline")
    }
    pub async fn finish(mut self) {
        self.input.write_all(b"quit\n").await.unwrap();
        self.input.flush().await.unwrap();
        assert!(
            tokio::time::timeout(Duration::from_secs(5), self.process.wait())
                .await
                .unwrap()
                .unwrap()
                .success()
        );
    }
}

pub async fn child() {
    let directory = PathBuf::from(
        std::env::var_os("FASTGENTIC_PRIVATE_CACHE_CHILD")
            .expect("private fixture directory required"),
    );
    let config: Value =
        serde_json::from_slice(&std::fs::read(directory.join("config.json")).unwrap()).unwrap();
    let scope: Scope = serde_json::from_value(config["scope"].clone()).unwrap();
    let name = config["name"].as_str().unwrap();
    let policy = serde_json::from_value(config["cache_policy"].clone()).unwrap();
    let binding = StoreBinding::with_cache_policy(scope.clone(), policy).unwrap();
    let runtime = RuntimeGrant {
        actor: ACTOR.into(),
        scope: scope.clone(),
        handles: [name.into()].into(),
    };
    let decryption = Grant {
        actor: ACTOR.into(),
        scope,
        names: [name.into()].into(),
        operations: [Operation::Decrypt].into(),
    };
    let ca = std::fs::read(directory.join("ca.pem")).unwrap();
    let provider = VaultTransit::new(
        config["endpoint"].as_str().unwrap(),
        "envelope",
        2,
        Some(&ca),
        false,
    )
    .unwrap();
    let token = Zeroizing::new(std::fs::read_to_string(directory.join("token")).unwrap());
    let input = std::sync::Arc::new(tokio::sync::Mutex::new(tokio::io::stdin()));
    let mut active = true;
    loop {
        let command = {
            let mut input = input.lock().await;
            tokio::time::timeout(Duration::from_secs(60), line(&mut *input))
                .await
                .unwrap()
                .unwrap()
        };
        if command == "quit" {
            break;
        }
        let result = match command.as_str() {
            "invalidate" => {
                binding.invalidate(&runtime, ACTOR, name).unwrap();
                json!({"invalidated":true})
            }
            "revoke" => {
                active = false;
                json!({"revoked":true})
            }
            "resolve" | "outage" => {
                let actor = if active { ACTOR } else { "revoked-runtime" };
                let outage = command == "outage";
                let reply = binding
                    .resolve(
                        actor,
                        name,
                        (&runtime, &decryption),
                        &provider,
                        |request| {
                            let input = input.clone();
                            async move {
                                if outage {
                                    return Err(Error::Unavailable);
                                }
                                let mut output = tokio::io::stdout();
                                let bytes =
                                    serde_json::to_vec(&request).map_err(|_| Error::Integrity)?;
                                output
                                    .write_all(b"\nFG_QUERY:")
                                    .await
                                    .map_err(|_| Error::Unavailable)?;
                                output
                                    .write_all(&bytes)
                                    .await
                                    .map_err(|_| Error::Unavailable)?;
                                output
                                    .write_all(b"\n")
                                    .await
                                    .map_err(|_| Error::Unavailable)?;
                                output.flush().await.map_err(|_| Error::Unavailable)?;
                                let mut input = input.lock().await;
                                let reply =
                                    line(&mut *input).await.map_err(|_| Error::Unavailable)?;
                                serde_json::from_str(&reply).map_err(|_| Error::Integrity)
                            }
                        },
                        || Ok(Zeroizing::new(token.to_string())),
                    )
                    .await;
                match reply {
                    Ok(Some(value)) => {
                        json!({"digest":fastgentic_kernel::artifact::digest(&value)})
                    }
                    Ok(None) => json!({"missing":true}),
                    Err(Error::Denied) => json!({"denied":true}),
                    Err(Error::Unavailable) => json!({"unavailable":true}),
                    Err(_) => panic!("private credential process failed validation"),
                }
            }
            _ => panic!("unsupported private fixture command"),
        };
        let bytes = serde_json::to_vec(&result).unwrap();
        let mut output = tokio::io::stdout();
        output.write_all(b"\nFG_RESULT:").await.unwrap();
        output.write_all(&bytes).await.unwrap();
        output.write_all(b"\n").await.unwrap();
        output.flush().await.unwrap();
    }
}
