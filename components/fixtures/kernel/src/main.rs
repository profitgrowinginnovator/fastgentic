#[cfg(feature = "delegation")]
wit_bindgen::generate!({path:"../../../wit/execution",world:"delegating-application",generate_all});
#[cfg(not(feature = "delegation"))]
wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use fastgentic::runtime::{
    host,
    types::{Context, ErrorCode, Failure, StepResult},
};
use serde_json::{Value, json};
struct Application;
impl exports::fastgentic::runtime::application::Guest for Application {
    fn describe() -> Vec<u8> {
        br#"{"fixture":true,"abi":"0.1.0"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        br#"{"application_id":"signed-fixture","capabilities":{"echo":{"kind":"example.echo@1"}},"schema_version":"1.0"}"#.to_vec()
    }
    async fn step(context: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
        let Ok(value) = serde_json::from_slice::<Value>(&input) else {
            return StepResult::Failed(Failure {
                code: ErrorCode::InvalidInput,
                retryable: false,
            });
        };
        if context.capability == "future-store" && value == json!({"op":"health"}) {
            return StepResult::Completed(br#"{"type":"health","value":{"contract_version":1,"provider":"future.engine","version":"build-z","schema":1,"health":"degraded","ready":true}}"#.to_vec());
        }
        if context.capability == "policy-fixture" && value["op"] == "authorize" {
            let mut decision = json!({"contract_version":1,"tenant":context.tenant,"actor":context.actor,"scopes":["invoke:app"],"expires_unix_ms":4102444800000_u64});
            match context.actor.as_str() {
                "widen" => decision["scopes"] = json!(["invoke:app", "extra"]),
                "cross" => decision["tenant"] = json!("other"),
                "expired" => decision["expires_unix_ms"] = json!(1),
                _ => {}
            }
            return StepResult::Completed(decision.to_string().into_bytes());
        }
        #[cfg(feature = "delegation")]
        {
            use fastgentic::runtime::types::WaitState;
            match context.capability.as_str() {
                "fixture-review" => match checkpoint.as_deref(){
                    None=>{
                        let child=fastgentic::execution::delegation::spawn(
                            "assess".into(),"invoice.assess@1".into(),
                            br#"{"amount":6120,"duplicate":false,"note":"sensitive-fixture"}"#.to_vec(),
                            vec!["invoke:policy".into(),"invoke:model".into()],"agent".into()
                        ).await;
                        let StepResult::Completed(id)=child else{return child};
                        return StepResult::Waiting(WaitState{subscription:format!("child:{}",String::from_utf8(id).unwrap()),checkpoint:b"review".to_vec(),deadline_unix_ms:None});
                    }
                    Some(b"review")=>{
                        if value["status"]!="completed"{return StepResult::Failed(Failure{code:ErrorCode::InvalidInput,retryable:false});}
                        return StepResult::Waiting(WaitState{subscription:"decision".into(),checkpoint:b"finish".to_vec(),deadline_unix_ms:None});
                    }
                    Some(b"finish")=>return StepResult::Completed(json!({"approved":value["payload"]["approve"]==true}).to_string().into_bytes()),
                    _=>return StepResult::Failed(Failure{code:ErrorCode::InvalidInput,retryable:false})
                },
                "fixture-retriever"=>{
                    let hit=json!({"id":"guide","version":1});
                    let output=if value["op"]=="search"{json!({"citations":[hit]})}else{json!({"citation":hit})};
                    return StepResult::Completed(output.to_string().into_bytes())
                }
                "fixture-model"=>return StepResult::Completed(json!({"model":"0".repeat(64),"tokens":{"input":30,"output":8},"response":{"decision":"clear","tool":"none","finding":"none"}}).to_string().into_bytes()),
                _=>{}
            }
        }
        // Fixtures only. These cases never appear in the generic native kernel.
        match value.get("test").and_then(Value::as_str) {
            #[cfg(feature = "delegation")]
            Some("spawn") => {
                if checkpoint.is_some() {
                    return StepResult::Completed(input);
                }
                let grants: Vec<String> = value["grants"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap().to_owned())
                    .collect();
                let start = || {
                    fastgentic::execution::delegation::spawn(
                        "app".into(),
                        "test.flow@1".into(),
                        br#"{"test":"scopes"}"#.to_vec(),
                        grants.clone(),
                        "research".into(),
                    )
                };
                match start().await {
                    StepResult::Completed(id) => {
                        assert!(matches!(start().await, StepResult::Completed(same) if same == id));
                        StepResult::Waiting(fastgentic::runtime::types::WaitState {
                            subscription: format!("child:{}", String::from_utf8(id).unwrap()),
                            checkpoint: b"ready".to_vec(),
                            deadline_unix_ms: None,
                        })
                    }
                    other => other,
                }
            }
            #[cfg(feature = "delegation")]
            Some("scopes") => StepResult::Completed(serde_json::to_vec(&context.scopes).unwrap()),
            Some("provider-contract") => {
                let route = value["route"].as_str().unwrap();
                host::dispatch(
                    format!("invoke:{route}"),
                    route.into(),
                    format!("local.{route}@1"),
                    value["request"].to_string().into_bytes(),
                    "provider-operation".into(),
                )
                .await
            }
            Some("artifact") => {
                host::dispatch(
                    "invoke:artifacts".into(),
                    "artifacts".into(),
                    "local.artifacts@1".into(),
                    br#"{"op":"put","data_hex":"cafe"}"#.to_vec(),
                    "write".into(),
                )
                .await
            }
            Some("connect") => {
                let addr = value.get("addr").and_then(Value::as_str).unwrap_or("");
                StepResult::Completed(
                    std::net::TcpStream::connect(addr)
                        .is_ok()
                        .to_string()
                        .into_bytes(),
                )
            }
            Some("external") => {
                if checkpoint.is_some() {
                    return StepResult::Completed(b"42".to_vec());
                }
                match host::dispatch(
                    "invoke:counter".into(),
                    "counter".into(),
                    "example.counter@1".into(),
                    br#"{"test":"increment"}"#.to_vec(),
                    "increment".into(),
                )
                .await
                {
                    StepResult::Completed(_) => StepResult::Runnable(vec![42]),
                    other => other,
                }
            }
            Some("increment") => {
                use std::io::Write;
                let mut f = std::fs::OpenOptions::new()
                    .append(true)
                    .create(true)
                    .open("/counter/effects")
                    .unwrap();
                f.write_all(b"x").unwrap();
                f.sync_all().unwrap();
                StepResult::Completed(b"1".to_vec())
            }
            Some("durable-wait") => match checkpoint {
                None => StepResult::Waiting(fastgentic::runtime::types::WaitState {
                    subscription: "fixture-event".into(),
                    checkpoint: b"ready".to_vec(),
                    deadline_unix_ms: None,
                }),
                Some(data) if data == b"ready" => StepResult::Completed(b"99".to_vec()),
                Some(_) => StepResult::Failed(Failure {
                    code: ErrorCode::InvalidInput,
                    retryable: false,
                }),
            },
            Some("checkpoint") => match checkpoint {
                None => StepResult::Runnable(vec![0, 255, 17]),
                Some(data) if data == [0, 255, 17] => StepResult::Completed(b"42".to_vec()),
                Some(_) => StepResult::Failed(Failure {
                    code: ErrorCode::InvalidInput,
                    retryable: false,
                }),
            },
            Some("identity") => StepResult::Completed(
                serde_json::to_vec(&json!({"actor":context.actor,"tenant":context.tenant}))
                    .unwrap(),
            ),
            Some("dispatch") => {
                host::dispatch(
                    "invoke:echo".into(),
                    "echo".into(),
                    "example.echo@1".into(),
                    br#"{"test":"identity","actor":"forged"}"#.to_vec(),
                    "effect-1".into(),
                )
                .await
            }
            Some("cross-tenant") => {
                host::dispatch(
                    "invoke:foreign".into(),
                    "foreign".into(),
                    "example.echo@1".into(),
                    b"{}".to_vec(),
                    "effect-2".into(),
                )
                .await
            }
            Some("unknown") => {
                host::dispatch(
                    "invoke:missing".into(),
                    "missing".into(),
                    "example.echo@1".into(),
                    b"{}".to_vec(),
                    "effect-3".into(),
                )
                .await
            }
            Some("recurse") => {
                host::dispatch(
                    "invoke:echo".into(),
                    "echo".into(),
                    "example.echo@1".into(),
                    input,
                    "effect-recursive".into(),
                )
                .await
            }
            Some("wait") => {
                wasip3::clocks::monotonic_clock::wait_for(10_000_000_000).await;
                StepResult::Completed(b"null".to_vec())
            }
            Some("fuel") => {
                let mut x = 0u64;
                loop {
                    x = std::hint::black_box(x.wrapping_add(1));
                }
            }
            Some("memory") => {
                let data = vec![7u8; 32 * 1024 * 1024];
                StepResult::Completed(
                    serde_json::to_vec(&std::hint::black_box(data).len()).unwrap(),
                )
            }
            Some("network") => StepResult::Completed(
                serde_json::to_vec(&std::net::TcpStream::connect("127.0.0.1:9").is_ok()).unwrap(),
            ),
            Some("filesystem") => StepResult::Completed(
                serde_json::to_vec(&std::fs::read("/etc/passwd").is_ok()).unwrap(),
            ),
            _ => StepResult::Completed(input),
        }
    }
}
export!(Application);
fn main() {}
