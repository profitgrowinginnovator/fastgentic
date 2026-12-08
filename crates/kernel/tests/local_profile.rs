use ed25519_dalek::{Signature, SigningKey};
use fastgentic_kernel::{
    ExecutionStoreBinding, artifact,
    contracts::{ErrorCode, StepResult},
};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    time::{Duration, Instant},
};
mod profile_support;
use profile_support::*;
#[tokio::test]
async fn local_profile() {
    let dir = root()
        .join("target/pr-05")
        .join(format!("test-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let local = std::fs::read(root().join("target/pr-05/local.wasm")).unwrap();
    let k = kernel();
    for route in ["artifacts", "queue", "secrets", "execution-store"] {
        let path = dir.join(route);
        std::fs::create_dir(&path).unwrap();
        register(
            &k,
            route,
            &local,
            &[
                format!("fs:{route}"),
                "execution-store.manage".into(),
                "secret:one".into(),
            ],
            Some(&path),
        )
        .await;
    }
    let sql_dir = dir.join("sql");
    std::fs::create_dir(&sql_dir).unwrap();
    let catalogue = dir.join("statements");
    std::fs::create_dir(&catalogue).unwrap();
    let sql_scopes = [
        "fs:sql".into(),
        "sql:create".into(),
        "sql:insert".into(),
        "sql:lookup".into(),
    ];
    for (name, query) in [
        (
            "create",
            "CREATE TABLE item(id INTEGER PRIMARY KEY,label TEXT NOT NULL)",
        ),
        ("insert", "INSERT INTO item(id,label) VALUES(?,?)"),
        ("lookup", "SELECT label FROM item WHERE id=?"),
    ] {
        std::fs::write(catalogue.join(format!("{name}.sql")), query).unwrap();
    }
    register(&k, "sql", &local, &sql_scopes, Some(&sql_dir)).await;
    for (statement, parameters) in [("create", json!([])), ("insert", json!([1, "hello"]))] {
        value(
            call(
                &k,
                "sql",
                &sql_scopes,
                json!({"statement":statement,"parameters":parameters}),
            )
            .await,
        );
    }
    assert_eq!(
        value(
            call(
                &k,
                "sql",
                &sql_scopes,
                json!({"statement":"lookup","parameters":[1]})
            )
            .await
        )["rows"],
        json!([["hello"]])
    );
    assert!(
        matches!(call(&k,"sql",&["fs:sql".into()],json!({"statement":"lookup","parameters":[1]})).await,StepResult::Failed(f) if f.code==ErrorCode::Denied)
    );
    let grants = ["fs:artifacts".into()];
    let digest = artifact::digest(&[0xca, 0xfe]);
    let put = json!({"op":"put","data_hex":"cafe"});
    assert_eq!(
        value(call(&k, "artifacts", &grants, put.clone()).await)["digest"],
        digest
    );
    assert!(
        matches!(call(&k,"artifacts",&[],put.clone()).await,StepResult::Failed(f) if f.code==ErrorCode::Denied)
    );
    assert_eq!(
        value(
            call(
                &k,
                "artifacts",
                &grants,
                json!({"op":"get","digest":digest})
            )
            .await
        )["data_hex"],
        "cafe"
    );
    assert!(
        matches!(call(&k,"artifacts",&grants,json!({"op":"get","digest":"00".repeat(32)})).await,StepResult::Failed(f) if f.code==ErrorCode::Unavailable)
    );
    let q = ["fs:queue".into()];
    for op in [
        json!({"op":"enqueue","id":"a","data_hex":"ab"}),
        json!({"op":"next"}),
        json!({"op":"receive","id":"a"}),
        json!({"op":"ack","id":"a"}),
        json!({"op":"enqueue","id":"a","data_hex":"ab"}),
    ] {
        value(call(&k, "queue", &q, op).await);
    }
    assert!(matches!(
        call(&k, "queue", &q, json!({"op":"receive","id":"a"})).await,
        StepResult::Failed(_)
    ));
    std::fs::write(dir.join("secrets/one"), [21; 32]).unwrap();
    let sig = value(
        call(
            &k,
            "secrets",
            &["fs:secrets".into(), "secret:one".into()],
            json!({"op":"sign","name":"one","data_hex":"beef"}),
        )
        .await,
    );
    SigningKey::from_bytes(&[21; 32])
        .verifying_key()
        .verify_strict(
            &[0xbe, 0xef],
            &Signature::from_slice(&hex::decode(sig["signature"].as_str().unwrap()).unwrap())
                .unwrap(),
        )
        .unwrap();
    assert!(
        matches!(call(&k,"secrets",&["fs:secrets".into()],json!({"op":"resolve","name":"one"})).await,StepResult::Failed(f) if f.code==ErrorCode::Denied)
    );
    let state = ["fs:execution-store".into(), "execution-store.manage".into()];
    assert_eq!(
        value(call(&k, "execution-store", &state, json!({"op":"health"})).await)["value"]["schema"],
        1
    );
    let definition = k
        .export_definition(actor("artifacts", &grants), "artifacts".into())
        .await
        .unwrap();
    assert_eq!(
        definition,
        std::fs::read(root().join("examples/infrastructure/local.json"))
            .unwrap()
            .trim_ascii_end()
    );
    drop(k);
    let k = kernel();
    register(
        &k,
        "artifacts",
        &local,
        &grants,
        Some(&dir.join("artifacts")),
    )
    .await;
    assert_eq!(
        value(
            call(
                &k,
                "artifacts",
                &grants,
                json!({"op":"get","digest":digest})
            )
            .await
        )["data_hex"],
        "cafe"
    );
    let alternate = std::fs::read(root().join("target/pr-05/sharded.wasm")).unwrap();
    let other = dir.join("sharded");
    std::fs::create_dir(&other).unwrap();
    register(&k, "artifacts", &alternate, &grants, Some(&other)).await;
    assert_eq!(
        value(call(&k, "artifacts", &grants, put).await)["digest"],
        digest
    );
    assert!(other.join(&digest[..2]).join(&digest).is_file());
    std::fs::remove_dir_all(dir).unwrap();
}

fn client(addr: SocketAddr, token: String) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let end = Instant::now() + Duration::from_secs(35);
        let mut stream = loop {
            match TcpStream::connect_timeout(&addr, Duration::from_millis(200)) {
                Ok(stream) => break stream,
                Err(_) if Instant::now() < end => std::thread::sleep(Duration::from_millis(30)),
                Err(e) => panic!("listener unavailable: {e}"),
            }
        };
        stream
            .set_read_timeout(Some(Duration::from_secs(40)))
            .unwrap();
        let body = r#"{"test":"artifact"}"#;
        write!(stream,"POST /invoke HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    })
}
#[tokio::test]
async fn scoped_sockets_and_concurrent_requests() {
    let dir = root()
        .join("target/pr-05")
        .join(format!("network-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let local = std::fs::read(root().join("target/pr-05/local.wasm")).unwrap();
    let fixture =
        std::fs::read(root().join("target/wasm32-wasip3/debug/kernel-fixture.wasm")).unwrap();
    let k = kernel();
    let echo = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = echo.local_addr().unwrap();
    let connect = format!("tcp:connect:{addr}");
    let app_scopes = [
        connect.clone(),
        "invoke:artifacts".into(),
        "fs:artifacts".into(),
    ];
    register(&k, "app", &fixture, &app_scopes, None).await;
    let probe = json!({"test":"connect","addr":addr.to_string()});
    assert_eq!(value(call(&k, "app", &[], probe.clone()).await), false);
    assert_eq!(value(call(&k, "app", &[connect], probe).await), true);
    drop(echo);
    let store_scopes = vec!["fs:execution-store".into(), "execution-store.manage".into()];
    for (name, grants) in [
        ("execution-store", store_scopes.clone()),
        ("artifacts", vec!["fs:artifacts".into()]),
    ] {
        let path = dir.join(name);
        std::fs::create_dir(&path).unwrap();
        register(&k, name, &local, &grants, Some(&path)).await;
    }
    let binding = ExecutionStoreBinding {
        route: "execution-store".into(),
        contract: contract("execution-store"),
        principal: actor("execution-store", &store_scopes),
    };
    let reserved: Vec<_> = (0..3)
        .map(|_| TcpListener::bind("127.0.0.1:0").unwrap())
        .collect();
    let ports: Vec<_> = reserved.iter().map(|l| l.local_addr().unwrap()).collect();
    let token = "A".repeat(48);
    let mut scopes = vec![
        format!("http:token-sha256:{}", artifact::digest(token.as_bytes())),
        "invoke:app".into(),
        "invoke:artifacts".into(),
        "fs:artifacts".into(),
    ];
    scopes.extend(ports.iter().map(|a| format!("tcp:listen:{a}")));
    register(&k, "http", &local, &scopes, None).await;
    drop(reserved);
    let rejected = client(ports[0], "x".repeat(48));
    let denied = call(
        &k,
        "http",
        &scopes,
        json!({"listen":ports[0].to_string(),"target":"app","contract":contract("app")}),
    )
    .await;
    assert!(matches!(denied,StepResult::Failed(f) if f.code==ErrorCode::Denied));
    assert!(
        rejected
            .join()
            .unwrap()
            .starts_with("HTTP/1.1 403 Forbidden")
    );
    let mut tasks = Vec::new();
    let mut clients = Vec::new();
    for (i, port) in ports.into_iter().skip(1).enumerate() {
        let id = format!("http-{i}");
        let user = actor("http", &scopes);
        k.start_execution(
            &binding,
            &user,
            id.clone(),
            "http".into(),
            contract("http"),
            json!({"listen":port.to_string(),"target":"app","contract":contract("app")})
                .to_string(),
            "local".into(),
        )
        .await
        .unwrap();
        clients.push(client(port, token.clone()));
        let k = k.clone();
        let b = binding.clone();
        tasks.push(tokio::spawn(async move {
            k.drive_step(&b, user, id, format!("w{i}"), Default::default())
                .await
                .unwrap()
        }));
    }
    for task in tasks {
        let row = task.await.unwrap();
        assert_eq!(
            row.status,
            fastgentic_contracts::execution::Status::Completed,
            "failure {:?}",
            row.failure
        );
    }
    for client in clients {
        let response = client.join().unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert_eq!(
            serde_json::from_str::<Value>(response.split_once("\r\n\r\n").unwrap().1).unwrap()["digest"],
            artifact::digest(&[0xca, 0xfe])
        );
    }
    drop(k);
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
#[ignore = "requires the composed PR-10 profiles from scripts/pr10"]
async fn enterprise_profile_definition_round_trip() {
    for (directory, name) in [
        ("sql-profile", "postgres"),
        ("vault-profile", "postgres-vault"),
        ("durable-profile", "postgres-durable"),
        ("broker-profile", "enterprise-broker"),
        ("identity-profile", "enterprise-identity"),
        ("review-profile", "enterprise-review"),
    ] {
        let folder = root().join("target/pr-10").join(directory);
        let wasm = std::fs::read(folder.join("infrastructure.wasm")).unwrap();
        let lock: Value =
            serde_json::from_slice(&std::fs::read(folder.join("lock.json")).unwrap()).unwrap();
        assert_eq!(lock["composed"], artifact::digest(&wasm));
        let k = kernel();
        register(&k, "profile", &wasm, &[], None).await;
        let bytes = k
            .export_definition(actor("profile", &[]), "profile".into())
            .await
            .unwrap();
        let expected =
            std::fs::read(root().join(format!("examples/infrastructure/{name}.json"))).unwrap();
        assert_eq!(bytes, expected.trim_ascii_end(), "{name}");
        println!(
            "{name} {} definition bytes, component {}",
            bytes.len(),
            lock["composed"]
        );
    }
}

#[tokio::test]
#[ignore = "requires retained PR-09 and signed PR-10 fixtures"]
async fn signed_future_and_released_health() {
    use fastgentic_contracts::execution::{Request, Response};
    let k = kernel();
    for (route, path, scope, provider) in [
        (
            "future-store",
            "target/pr-10/fixtures/kernel-fixture.wasm",
            "",
            "future.engine",
        ),
        (
            "execution-store",
            "target/pr-09/human-profile/infrastructure.wasm",
            "fs:state",
            "sqlite",
        ),
    ] {
        let artifact = std::fs::read(root().join(path)).unwrap();
        let folder = root()
            .join("target/pr-10")
            .join(format!("health-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let grants = if scope.is_empty() {
            vec![]
        } else {
            vec!["execution-store.manage".into(), format!("fs:{route}")]
        };
        register(
            &k,
            route,
            &artifact,
            &grants,
            (!scope.is_empty()).then_some(folder.as_path()),
        )
        .await;
        let binding = ExecutionStoreBinding {
            principal: actor(route, &grants),
            route: route.into(),
            contract: contract(route),
        };
        let Response::Health(report) = k.store_request(&binding, &Request::Health).await.unwrap()
        else {
            panic!()
        };
        assert_eq!(report.provider, provider);
        assert!(report.compatible() && report.ready);
        k.require_ready_store(&binding).await.unwrap();
        println!(
            "signed health: {} {} schema {}",
            report.provider, report.version, report.schema
        );
    }
}
