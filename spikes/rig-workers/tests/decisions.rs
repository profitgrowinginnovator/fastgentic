#![cfg(feature = "http-tls")]
use fastgentic_provider_contracts::{
    Scope,
    model::{decision::*, *},
};
use fastgentic_rig_p3_probe::{
    native::Endpoint,
    structured::{Schema, complete_before},
};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    time::{Duration, Instant},
};

fn plan(jev: bool) -> DecisionPlan {
    serde_json::from_value(json!({
"schema_version":1,"route":"decision-model","profile":"triage","model":if jev{"jev-1.13.0"}else{"gemma3:latest"},
"provider":if jev{"jev"}else{"ollama"},"schema_binding":"route-v1","fields":["message"],"max_output_tokens":128,
"question":{"id":"route","version":1,"kind":{"choice":["billing","technical"]},"instructions":"Choose billing for payments or refunds, technical for software problems."}
})).unwrap()
}
async fn call(plan: &DecisionPlan, authority: &str) -> StructuredReply {
    let scope = Scope {
        project: "fixture".into(),
        environment: "test".into(),
        application: "desk".into(),
        tenant: "firm".into(),
    };
    let jev = plan.provider == Provider::Jev;
    let profile = Profile {
        schema_version: 1,
        name: plan.profile.clone(),
        scope: scope.clone(),
        provider: plan.provider,
        model: plan.model.clone(),
        endpoint_binding: "approved".into(),
        secret_reference: jev.then(|| SecretReference {
            scope: scope.clone(),
            name: "fixture".into(),
        }),
        embedding: None,
        capabilities: [Capability::Structured].into(),
        max_output_tokens: 128,
        timeout_ms: 90000,
    };
    let grant = Grant {
        actor: "worker".into(),
        scope: scope.clone(),
        profiles: [plan.profile.clone()].into(),
        capabilities: profile.capabilities.clone(),
        secret_handles: ["fixture".into()].into(),
    };
    let request = plan
        .request(&json!({"message":"My credit card was charged twice, please refund."}))
        .unwrap();
    let mut cross_tenant = scope.clone();
    cross_tenant.tenant = "other".into();
    assert_eq!(
        profile.authorize_structured(&grant, "worker", &cross_tenant, &request),
        Err(ModelError::Denied)
    );
    let mut incompatible = request.clone();
    incompatible.operation = if jev {
        StructuredOperation::LocalDecision
    } else {
        StructuredOperation::JevDecision
    };
    assert_eq!(
        profile.authorize_structured(&grant, "worker", &scope, &incompatible),
        Err(ModelError::Denied)
    );
    let mut schema = json!({"type":"object","properties":{"id":{"type":"string","const":"route"},"answer":{"type":"string","enum":["billing","technical"]}},"required":["id","answer"],"additionalProperties":false});
    match &plan.question.kind {
        Judgment::Statement => schema["properties"]["answer"] = json!({"type":"boolean"}),
        Judgment::Score(_) => schema["properties"]["answer"] = json!({"type":"number"}),
        Judgment::Choice(_) => {}
    }
    if jev {
        schema["properties"]["confidence_bps"] =
            json!({"type":"integer","minimum":0,"maximum":10000});
        schema["required"] = json!(["id", "answer", "confidence_bps"])
    }
    let schema = Schema::new(schema).unwrap();
    let url = if jev {
        format!("{authority}/v1/systemone")
    } else {
        authority.into()
    };
    let endpoint = Endpoint::new("approved", &url, &[authority.into()].into(), true).unwrap();
    let start = Instant::now();
    let cancelled = complete_before(
        &profile,
        (&grant, "worker", &scope),
        &request,
        &endpoint,
        &schema,
        |_| async { panic!("expired request must stop before resolution") },
        start - Duration::from_secs(1),
    )
    .await;
    assert!(matches!(
        cancelled,
        StructuredReply::Rejected {
            code: ModelError::Timeout
        }
    ));
    let reply = complete_before(
        &profile,
        (&grant, "worker", &scope),
        &request,
        &endpoint,
        &schema,
        |_| async {
            assert!(jev);
            Ok("synthetic-fixture".to_string())
        },
        start + Duration::from_secs(90),
    )
    .await;
    println!("elapsed_ms={} {reply:?}", start.elapsed().as_millis());
    reply
}
#[tokio::test]
#[ignore = "requires installed local gemma3:latest"]
async fn live_local_decision() {
    let mut p = plan(false);
    let StructuredReply::Completed { result } = call(&p, "http://127.0.0.1:11434").await else {
        panic!("expected valid model judgment")
    };
    let receipt = p.receipt(result.clone()).unwrap();
    assert_eq!(receipt["answer"], "billing");
    assert_eq!(receipt["confidence_bps"], Value::Null);
    p.minimum_confidence_bps = Some(8500);
    let receipt = p.receipt(result).unwrap();
    assert_eq!(receipt["abstained"], true);
    assert_eq!(receipt["answer"], Value::Null);
}
#[tokio::test]
async fn jev_system_one_fixture() {
    for (kind, answer, expected, bps) in [
        (
            "choice",
            json!({"type":"choice","choice":"billing","probabilities":{"billing":0.92,"technical":0.08},"confidence":0.92}),
            json!("billing"),
            9200,
        ),
        (
            "score",
            json!({"type":"score","score":0.75,"probabilities":{"0":0.25,"1":0.75},"legend":{"0":"low","1":"high"},"confidence":0.75}),
            json!(0.75),
            7500,
        ),
        (
            "noul",
            json!({"type":"noul","noul":0.25}),
            json!(false),
            7500,
        ),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let authority = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut bytes = Vec::new();
            while !bytes.ends_with(b"\r\n\r\n") {
                assert!(bytes.len() < 8192);
                bytes.push(stream.read_u8().await.unwrap())
            }
            let headers = String::from_utf8(bytes).unwrap().to_ascii_lowercase();
            assert!(headers.starts_with("post /v1/systemone "));
            assert!(headers.contains("authorization: bearer synthetic-fixture"));
            let len: usize = headers
                .lines()
                .find_map(|s| s.strip_prefix("content-length: "))
                .unwrap()
                .parse()
                .unwrap();
            assert!(len < 8192);
            let mut body = vec![0; len];
            stream.read_exact(&mut body).await.unwrap();
            let data: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(data["questions"]["route"]["type"], kind);
            assert_eq!(data["model"], "jev-1.13.0");
            assert!(data["state"]["message"].is_string());
            let body=json!({"model":"jev-1.13.0","answers":{"route":answer},"usage":{"input_tokens":42,"output_tokens":8}}).to_string();
            stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
        });
        let mut p = plan(true);
        match kind {
            "score" => p.question.kind = Judgment::Score(vec!["low".into(), "high".into()]),
            "noul" => p.question.kind = Judgment::Statement,
            _ => {}
        }
        let reply = call(&p, &authority).await;
        tokio::time::timeout(Duration::from_secs(2), server)
            .await
            .unwrap()
            .unwrap();
        let StructuredReply::Completed { result } = reply else {
            panic!("fixture failed")
        };
        let receipt = p.receipt(result.clone()).unwrap();
        assert_eq!(receipt["answer"], expected);
        assert_eq!(receipt["confidence_bps"], bps);
        p.minimum_confidence_bps = Some(9500);
        assert_eq!(p.receipt(result).unwrap()["abstained"], true);
    }
}
#[tokio::test]
async fn local_decisions_deny_non_loopback_and_unknown_delivery_never_retries() {
    let p = plan(false);
    assert!(matches!(
        call(&p, "https://example.invalid:443").await,
        StructuredReply::Rejected {
            code: ModelError::Denied
        }
    ));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let authority = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        stream.read_u8().await.unwrap();
        drop(stream);
        assert!(
            tokio::time::timeout(Duration::from_millis(500), listener.accept())
                .await
                .is_err()
        );
    });
    assert!(matches!(
        call(&p, &authority).await,
        StructuredReply::UnknownEffect { .. }
    ));
    server.await.unwrap();
}

#[tokio::test]
async fn cancel_dispatched_decision_closes_the_connection_without_retry() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let authority = format!("http://{}", listener.local_addr().unwrap());
    let worker = tokio::spawn(async move { call(&plan(false), &authority).await });
    let (mut socket, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
        .await
        .unwrap()
        .unwrap();
    tokio::time::timeout(Duration::from_secs(3), socket.read_u8())
        .await
        .unwrap()
        .unwrap();
    worker.abort();
    assert!(worker.await.unwrap_err().is_cancelled());
    let mut rest = Vec::new();
    let closed = tokio::time::timeout(Duration::from_secs(3), socket.read_to_end(&mut rest))
        .await
        .unwrap();
    assert!(closed.is_ok() || closed.unwrap_err().kind() == std::io::ErrorKind::ConnectionReset);
    assert!(
        tokio::time::timeout(Duration::from_millis(500), listener.accept())
            .await
            .is_err()
    );
}
