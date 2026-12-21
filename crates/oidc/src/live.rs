use super::*;
use crate::client::Login;
use serde_json::{Value, json};
use std::{
    env, fs,
    io::Write,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};
struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn random() -> String {
    let mut b = [0; 32];
    getrandom::fill(&mut b).unwrap();
    hex::encode(b)
}
fn port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}
fn sdk() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sdk/tests")
}
fn file(dir: &Path, name: &str, v: Value) {
    fs::write(dir.join(name), v.to_string()).unwrap()
}
fn config(issuer: &str, format: &str, client: &str, subject: &str, kind: &str) -> Config {
    serde_json::from_value(json!({"issuer":issuer,"format":format,"audience":if format=="rauthy"{client}else{"https://api.example.test"},"bindings":[{"client":client,"subject":subject,"kind":kind,"tenant":"demo","identity":"bound"}]})).unwrap()
}
fn rauthy(dir: &Path, port: u16, callback: &str, secret: &str, password: &str) -> Server {
    let src =
        PathBuf::from(env::var_os("RAUTHY_SOURCE").expect("provide extracted upstream checkout"));
    let bin = src.join("target/debug/rauthy").canonicalize().unwrap();
    let template = fs::read_to_string(src.join("config-local-test.toml")).unwrap();
    // Reuse the upstream test-only encryption configuration inside a disposable private directory.
    let section = |name: &str| {
        template
            .split(&format!("[{name}]"))
            .nth(1)
            .unwrap()
            .split("\n[")
            .next()
            .unwrap()
    };
    assert!(
        Command::new("openssl")
            .current_dir(dir)
            .args([
                "req",
                "-x509",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-keyout",
                "key.pem",
                "-out",
                "cert.pem",
                "-days",
                "1",
                "-subj",
                "/CN=localhost",
                "-addext",
                "subjectAltName=DNS:localhost",
                "-addext",
                "basicConstraints=critical,CA:FALSE"
            ])
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success()
    );
    let cfg = format!(
        r#"
[cluster]
node_id = 1
nodes = ["1 127.0.0.1:{raft} 127.0.0.1:{api}"]
listen_addr_api = "127.0.0.1"
listen_addr_raft = "127.0.0.1"
secret_raft = "{a}"
secret_api = "{b}"
[encryption]
{keys}
[bootstrap]
bootstrap_dir = "bootstrap"
admin_email = "owner@example.test"
password_plain = "{admin}"
[email]
rauthy_admin_email = "owner@example.test"
[server]
listen_address = "127.0.0.1"
port_https = {port}
scheme = "https"
pub_url = "localhost:{port}"
http_workers = 1
metrics_enable = false
[tls]
cert_path = "cert.pem"
key_path = "key.pem"
generate_self_signed = false
[webauthn]
rp_id = "localhost"
rp_origin = "https://localhost:{port}"
[pow]
difficulty = 10
"#,
        raft = crate::live::port(),
        api = crate::live::port(),
        a = random(),
        b = random(),
        keys = section("encryption"),
        admin = random()
    );
    fs::write(dir.join("config.toml"), cfg).unwrap();
    fs::create_dir(dir.join("bootstrap")).unwrap();
    file(dir, "bootstrap/groups.json", json!([{"name":"reviewers"}]));
    file(
        dir,
        "bootstrap/users.json",
        json!([{"id":"testmember00000000000001","email":"tester@example.test","password":{"Plain":password},"roles":["user"],"groups":["reviewers"],"enabled":true,"email_verified":true,"given_name":"Test","family_name":"Member"}]),
    );
    let mut user = json!({"id":"public-client","redirect_uris":[callback],"enabled":true,"flows_enabled":["authorization_code","refresh_token","urn:ietf:params:oauth:grant-type:device_code"],"access_token_alg":"RS256","id_token_alg":"RS256","auth_code_lifetime":120,"access_token_lifetime":10,"scopes":["openid","profile","groups"],"default_scopes":["openid","profile","groups"],"challenges":["S256"],"force_mfa":false});
    let mut service = user.clone();
    service["id"] = json!("worker");
    service["secret"] = json!({"Plain":secret});
    service["flows_enabled"] = json!(["client_credentials"]);
    service["challenges"] = Value::Null;
    user["allowed_origins"] = json!([Url::parse(callback).unwrap().origin().ascii_serialization()]);
    file(dir, "bootstrap/clients.json", json!([user, service]));
    let log = fs::File::create(dir.join("server.log")).unwrap();
    Server(
        Command::new(bin)
            .current_dir(dir)
            .env_remove("LOCAL_TEST")
            .env("DISABLE_APP_VERSION_CHECK", "true")
            .args(["serve", "-c", "config.toml"])
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .unwrap(),
    )
}
async fn ready(server: &mut Server, issuer: &str, dir: &Path) -> Provider {
    for _ in 0..600 {
        let mut builder = reqwest::Client::builder();
        if issuer.starts_with("https:") {
            builder = builder.tls_certs_only([reqwest::Certificate::from_pem(
                &fs::read(dir.join("cert.pem")).unwrap(),
            )
            .unwrap()]);
        }
        if let Some(p) = Provider::with_transport(issuer, true, builder).await {
            return p;
        }
        if server.0.try_wait().unwrap().is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("issuer unavailable")
}
#[tokio::test]
#[ignore = "disposable loopback Rauthy and Chromium"]
async fn native() {
    let dir = tempfile::tempdir().unwrap();
    let port = port();
    let issuer = format!("https://localhost:{port}/auth/v1/");
    let callback = format!("http://127.0.0.1:{}/callback", crate::live::port());
    let secret = random();
    let password = format!("Te1!{}", random());
    let mut server = rauthy(dir.path(), port, &callback, &secret, &password);
    let provider = ready(&mut server, &issuer, dir.path()).await;
    println!("Rauthy discovery ready");
    let app = Login::new(provider.clone(), "worker")
        .unwrap()
        .client_secret_post()
        .service(oauth2::ClientSecret::new(secret), &[])
        .await
        .expect("service");
    let check = |config: Config| {
        assert!(config.check(true));
        Verifier {
            provider: provider.clone(),
            config,
            keys: Mutex::new(None),
        }
    };
    let v = check(config(&issuer, "rauthy", "worker", "worker", "service"));
    assert_eq!(
        v.principal(app.access().unwrap())
            .await
            .expect("service token")
            .kind,
        PrincipalKind::Service
    );
    println!("service accepted");
    let (url, pending) = Login::new(provider.clone(), "public-client")
        .unwrap()
        .begin(&callback, &["openid".into(), "groups".into()])
        .unwrap();
    let mut child = Command::new("node")
        .arg(sdk().join("oidc-login.mjs"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            json!({"url":url.as_str(),"password":password,"callback":callback})
                .to_string()
                .as_bytes(),
        )
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let response: Value = serde_json::from_slice(&output.stdout).unwrap();
    let user = pending
        .finish(
            response["code"].as_str().unwrap().to_owned(),
            response["state"].as_str().unwrap(),
        )
        .await
        .expect("authorization");
    let mut cfg = config(
        &issuer,
        "rauthy",
        "public-client",
        "testmember00000000000001",
        "human",
    );
    cfg.bindings[0].required_groups.insert("reviewers".into());
    cfg.bindings[0].required_roles.insert("user".into());
    let verifier = check(cfg);
    assert_eq!(
        verifier
            .principal(user.access().unwrap())
            .await
            .expect("human")
            .kind,
        PrincipalKind::Human
    );
    let previous = user.access().unwrap().to_owned();
    tokio::time::sleep(Duration::from_secs(11)).await;
    assert!(user.access().is_none());
    assert!(verifier.principal(&previous).await.is_none());
    let renewed = user.refresh().await.expect("refresh");
    assert!(
        verifier
            .principal(renewed.access().unwrap())
            .await
            .is_some()
    );
    let revoked = renewed.logout().await;
    assert!(revoked, "revocation was not confirmed");
    println!(
        "human membership, expiry, refresh and local logout passed, remote revocation confirmed={revoked}"
    );
}
#[test]
fn profiles_fail_closed() {
    let mut c = config(
        "https://sso.example.test",
        "rauthy",
        "reader",
        "account",
        "human",
    );
    assert!(c.validate());
    assert!(
        !config(
            "https://sso.example.test",
            "rfc9068",
            "worker",
            "worker",
            "human"
        )
        .validate()
    );
    c.bindings.push(c.bindings[0].clone());
    assert!(!c.validate());
    for issuer in [
        "http://sso.example.test",
        "http://localhost",
        "https://127.0.0.1",
        "https://127.0.0.2",
        "https://[::ffff:127.0.0.1]",
        "https://id.localhost.",
        "https://sso.example.test#fragment",
    ] {
        assert!(!config(issuer, "rauthy", "client", "user", "human").validate());
    }
}
fn independent(dir: &Path, port: u16, secret: &str, life: u64) -> Server {
    let mut child = Command::new("node")
        .arg(sdk().join("oidc-issuer.mjs"))
        .stdin(Stdio::piped())
        .stderr(fs::File::create(dir.join("server.log")).unwrap())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            json!({"port":port,"secret":secret,"life":life})
                .to_string()
                .as_bytes(),
        )
        .unwrap();
    Server(child)
}
#[tokio::test]
#[ignore = "requires disposable loopback oidc-provider and Node 24"]
async fn rotation() {
    let dir = tempfile::tempdir().unwrap();
    let port = port();
    let issuer = format!("http://127.0.0.1:{port}");
    let secret = random();
    let mut server = independent(dir.path(), port, &secret, 90);
    let p = ready(&mut server, &issuer, dir.path()).await;
    let config = config(&issuer, "rfc9068", "worker", "worker", "service");
    let mut v = Verifier::connect(config.clone(), true).await.unwrap();
    let session = Login::new(p, "worker")
        .unwrap()
        .service(oauth2::ClientSecret::new(secret.clone()), &["read".into()])
        .await
        .expect("service client");
    let token = session.access().unwrap();
    exercise_gateway(dir.path(), &config, token).await;
    assert!(v.principal(token).await.is_some());
    v.config.issuer.push('/');
    assert!(v.principal(token).await.is_none());
    v.config = config.clone();
    v.config.audience.push('x');
    assert!(v.principal(token).await.is_none());
    v.config = config.clone();
    v.config.bindings[0].required_roles.insert("admin".into());
    assert!(v.principal(token).await.is_none());
    v.config = config.clone();
    v.config.bindings[0].subject = "other".into();
    assert!(v.principal(token).await.is_none());
    v.config = config.clone();
    let mut changed = token.as_bytes().to_vec();
    let i = token.rfind('.').unwrap() + 1;
    changed[i] = if changed[i] == b'A' { b'B' } else { b'A' };
    assert!(
        v.principal(std::str::from_utf8(&changed).unwrap())
            .await
            .is_none()
    );
    drop(server);
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let mut server = independent(dir.path(), port, &secret, 3);
    let p = ready(&mut server, &issuer, dir.path()).await;
    let rotated = Login::new(p, "worker")
        .unwrap()
        .service(oauth2::ClientSecret::new(secret), &["read".into()])
        .await
        .unwrap();
    let fresh = rotated.access().unwrap().to_owned();
    assert!(v.principal(&fresh).await.is_some());
    assert!(v.principal(token).await.is_none());
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert!(rotated.access().is_none());
    assert!(v.principal(&fresh).await.is_none());
}
async fn host(dir: &Path, tenant: &str, verifier: Verifier) -> fastgentic_host::ResidentHost {
    let deployment = dir.join("deployment.json");
    file(
        dir,
        "deployment.json",
        json!({"trust_roots":{},"routes":{},"identities":{"bound":{"actor":"member","tenant":tenant,"scopes":["platform:metrics"]}}}),
    );
    fastgentic_host::ResidentHost::load(&deployment)
        .await
        .unwrap()
        .with_verifier(Box::new(verifier))
        .unwrap()
}
async fn exercise_gateway(dir: &Path, config: &Config, token: &str) {
    use fastgentic_host::HostOperation;
    let gateway = host(
        dir,
        "demo",
        Verifier::connect(config.clone(), true).await.unwrap(),
    )
    .await;
    gateway
        .metrics_bearer(token, None, |name| {
            assert_eq!(name, "bound");
            Ok(())
        })
        .await
        .expect("authorized metrics");
    assert!(
        gateway
            .metrics_bearer(token, Some("bound"), |_| Ok(()))
            .await
            .is_err()
    );
    assert!(gateway.metrics_bearer("", None, |_| Ok(())).await.is_err());
    assert!(
        gateway
            .metrics_bearer("synthetic-dev-token", None, |_| Ok(()))
            .await
            .is_err()
    );
    let op = || HostOperation::Deliver {
        execution: "test".into(),
        revision: 1,
        subscription: "decision".into(),
        event_id: "decision".into(),
        payload: "{}".into(),
    };
    for kind in [PrincipalKind::Service, PrincipalKind::Agent] {
        let mut restricted = config.clone();
        restricted.bindings[0].kind = kind;
        let h = host(
            dir,
            "demo",
            Verifier::connect(restricted, true).await.unwrap(),
        )
        .await;
        assert!(
            h.dispatch_bearer(token, None, op(), |_| panic!("machine admitted as human"))
                .await
                .is_err()
        );
    }
    let other = host(
        dir,
        "other",
        Verifier::connect(config.clone(), true).await.unwrap(),
    )
    .await;
    assert!(
        other
            .metrics_bearer(token, None, |_| panic!("cross-tenant authorization"))
            .await
            .is_err()
    );
}

#[tokio::test]
#[ignore = "requires loopback oidc-provider and Chromium"]
async fn device() {
    let dir = tempfile::tempdir().unwrap();
    let port = port();
    let issuer = format!("http://127.0.0.1:{port}");
    let mut server = independent(dir.path(), port, &random(), 90);
    let provider = ready(&mut server, &issuer, dir.path()).await;
    let mut denied_provider = provider.clone();
    denied_provider.metadata.token_endpoint = format!("{issuer}/test-denied");
    let denied = Login::new(denied_provider, "device").unwrap();
    let mut displayed = false;
    let result = tokio::time::timeout(
        Duration::from_secs(8),
        denied.device(&["openid".into(), "read".into()], |_, _| displayed = true),
    )
    .await
    .expect("terminal device denial must stop polling");
    assert!(displayed && result.is_none());
    println!("device denial stopped polling");
    let login = Login::new(provider, "device").unwrap();
    let mut browser = None;
    let session = tokio::time::timeout(
        Duration::from_secs(35),
        login.device(&["openid".into(), "read".into()], |uri, code| {
            let mut child = Command::new("node")
                .arg(sdk().join("oidc-device.mjs"))
                .stdin(Stdio::piped())
                .spawn()
                .unwrap();
            child
                .stdin
                .take()
                .unwrap()
                .write_all(json!({"uri":uri,"code":code}).to_string().as_bytes())
                .unwrap();
            browser = Some(Server(child));
        }),
    )
    .await
    .unwrap()
    .expect("device login");
    assert!(browser.unwrap().0.wait().unwrap().success());
    let v = Verifier::connect(
        config(&issuer, "rfc9068", "device", "synthetic", "human"),
        true,
    )
    .await
    .unwrap();
    assert!(
        decode_header(session.access().unwrap()).is_ok(),
        "expected signed access token"
    );
    assert!(v.principal(session.access().unwrap()).await.is_some());
}

async fn signed_host(dir: &Path) -> fastgentic_host::ResidentHost {
    use sha2::{Digest, Sha256};
    let kit = PathBuf::from(env::var_os("REPLAY_KIT").unwrap());
    for line in include_str!("../tests/signed.sha256").lines() {
        let (pin, relative) = line.split_once("  ").unwrap();
        let bytes = fs::read(kit.join(relative)).unwrap();
        assert_eq!(hex::encode(Sha256::digest(&bytes)), pin);
        let path = dir.join(relative.strip_prefix("seed/").unwrap_or(relative));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    fs::create_dir_all(dir.join("state/executions")).unwrap();
    fs::create_dir_all(dir.join("state/business")).unwrap();
    fs::rename(
        dir.join("business.sqlite"),
        dir.join("state/business/business.sqlite"),
    )
    .unwrap();
    let mut d: Value =
        serde_json::from_slice(&fs::read(dir.join("deployment.template.json")).unwrap()).unwrap();
    d["routes"]
        .as_object_mut()
        .unwrap()
        .retain(|route, _| matches!(route.as_str(), "open_case" | "sql" | "execution-store"));
    d["identities"]["caller"]["scopes"] = json!([
        "invoke:open_case",
        "invoke:sql",
        "fs:sql",
        "sql:confirm_open",
        "sql:open_case"
    ]);
    file(dir, "deployment.json", d);
    fastgentic_host::ResidentHost::load(&dir.join("deployment.json"))
        .await
        .expect("signed deployment")
}
fn operation() -> fastgentic_host::HostOperation {
    fastgentic_host::HostOperation::Run {
        route: "open_case".into(),
        contract: "travel.open_case@1".into(),
        input: br#"{"case_id":"OIDC1","original_flight":"FG101","preference":"Evening"}"#.to_vec(),
        idempotency_key: Some("test-oidc-1".into()),
    }
}
#[tokio::test]
#[ignore = "needs signed RD-3 fixture plus Rauthy"]
async fn signed() {
    let dir = tempfile::tempdir().unwrap();
    let host = signed_host(dir.path()).await;
    let local = host.dispatch("caller", operation()).await.unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&local).unwrap()["status"],
        "completed"
    );
    let port = port();
    let issuer = format!("https://localhost:{port}/auth/v1/");
    let secret = random();
    let mut server = rauthy(
        dir.path(),
        port,
        "http://127.0.0.1:38001/callback",
        &secret,
        &random(),
    );
    let provider = ready(&mut server, &issuer, dir.path()).await;
    let app = Login::new(provider.clone(), "worker")
        .unwrap()
        .client_secret_post()
        .service(oauth2::ClientSecret::new(secret), &[])
        .await
        .unwrap();
    let mut cfg = config(&issuer, "rauthy", "worker", "worker", "service");
    cfg.bindings[0].tenant = "local".into();
    cfg.bindings[0].identity = "caller".into();
    let verifier = Verifier {
        config: cfg,
        provider,
        keys: Mutex::new(None),
    };
    let gateway = host.with_verifier(Box::new(verifier)).unwrap();
    let token = app.access().unwrap();
    let inspect = || gateway.dispatch_bearer(token, None, operation(), |_| Ok(()));
    assert_eq!(inspect().await.unwrap(), local);
    let mut new = operation();
    if let fastgentic_host::HostOperation::Run {
        input,
        idempotency_key,
        ..
    } = &mut new
    {
        *input =
            br#"{"case_id":"OIDC2","original_flight":"FG101","preference":"Evening"}"#.to_vec();
        *idempotency_key = Some("test-oidc-2".into());
    }
    let result = gateway
        .dispatch_bearer(token, None, new, |_| Ok(()))
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&result).unwrap()["status"],
        "completed"
    );
    drop(gateway);
    drop(server);
    let restored = fastgentic_host::ResidentHost::load(&dir.path().join("deployment.json"))
        .await
        .unwrap();
    assert!(
        restored
            .dispatch_bearer(token, None, operation(), |_| Ok(()))
            .await
            .is_err()
    );
    assert_eq!(
        restored.dispatch("caller", operation()).await.unwrap(),
        local
    );
    println!("local -> OIDC -> local signed receipt preserved");
}
