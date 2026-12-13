//! Authenticated metadata discovery never touches credentials or inference.
#![cfg(feature = "http-tls")]
use fastgentic_provider_contracts::{Scope, model::*};
use fastgentic_rig_p3_probe::{
    native::Endpoint,
    native_service::{Binding, EndpointRegistry, serve_one_registered_profile},
};
use rig_core::serde_json::{Value, json};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

#[tokio::test]
async fn discovery_refreshes_profiles_but_never_credentials_or_inference() {
    // An unserved listener proves discovery does not send even an HTTP probe.
    let model = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", model.local_addr().unwrap());
    let endpoint = Endpoint::new("fixture", &url, &[url.clone()].into(), true).unwrap();
    let scope = Scope {
        project: "project".into(),
        environment: "dev".into(),
        application: "app".into(),
        tenant: "tenant".into(),
    };
    let profile = Profile {
        schema_version: 1,
        name: "review".into(),
        scope: scope.clone(),
        provider: Provider::OpenaiCompatible,
        model: "fixture-model".into(),
        endpoint_binding: "fixture".into(),
        secret_reference: Some(SecretReference {
            scope: scope.clone(),
            name: "credential".into(),
        }),
        embedding: None,
        capabilities: [Capability::Chat, Capability::Stream, Capability::Tools].into(),
        max_output_tokens: 128,
        timeout_ms: 100,
    };
    let binding = Binding {
        grant: Grant {
            actor: "worker".into(),
            scope: scope.clone(),
            profiles: ["review".into()].into(),
            capabilities: profile.capabilities.clone(),
            secret_handles: ["credential".into()].into(),
        },
        profile,
        endpoint: endpoint.clone(),
        token: [b'a'; 64],
    };
    let endpoints = EndpointRegistry::new(vec![endpoint]).unwrap();
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = server.local_addr().unwrap();
    let task = tokio::spawn(async move {
        for scenario in 0..11 {
            let (stream, _) = tokio::time::timeout(Duration::from_secs(5), server.accept())
                .await
                .unwrap()
                .unwrap();
            serve_one_registered_profile(
                stream,
                &binding,
                &endpoints,
                || async {
                    assert!(
                        ![1, 2, 3, 4, 10].contains(&scenario),
                        "unauthorized discovery refreshed a profile"
                    );
                    if scenario == 5 {
                        return Err(ModelError::InvalidProfile);
                    }
                    if scenario == 6 {
                        tokio::time::sleep(Duration::from_secs(1)).await;
                    }
                    let mut profile = binding.profile.clone();
                    profile.model = "refreshed-model".into();
                    if scenario == 7 {
                        profile.secret_reference.as_mut().unwrap().name = "foreign".into();
                    }
                    if scenario == 8 {
                        profile.endpoint_binding = "foreign".into();
                    }
                    Ok(profile)
                },
                |_| async move {
                    assert_eq!(
                        scenario, 9,
                        "discovery/denied request resolved a credential"
                    );
                    Err(ModelError::Denied)
                },
            )
            .await
            .unwrap();
        }
    });
    for scenario in 0..11 {
        let mut request = json!({"schema_version":1,"actor":"worker","scope":scope,"capabilities":["chat","stream","tools"],"request":{"schema_version":1,"operation":"discover","profile":"review"}});
        match scenario {
            2 => request["actor"] = json!("foreign"),
            3 => request["scope"]["tenant"] = json!("foreign"),
            4 => request["request"]["endpoint"] = json!("http://169.254.169.254/"),
            9 | 10 => {
                request.as_object_mut().unwrap().remove("capabilities");
                request["request"] = json!({"schema_version":1,"operation":"stream","profile":"review","prompt":"credentialed signed stream","max_output_tokens":32});
                if scenario == 10 {
                    request["actor"] = json!("foreign");
                }
            }
            _ => {}
        }
        let bytes = rig_core::serde_json::to_vec(&request).unwrap();
        let mut stream = TcpStream::connect(address).await.unwrap();
        stream
            .write_all(&[if scenario == 1 { b'b' } else { b'a' }; 64])
            .await
            .unwrap();
        stream.write_u32(bytes.len() as u32).await.unwrap();
        stream.write_all(&bytes).await.unwrap();
        let reply = tokio::time::timeout(Duration::from_secs(2), async {
            let length = stream.read_u32().await.unwrap() as usize;
            assert!(length < 8192);
            let mut bytes = vec![0; length];
            stream.read_exact(&mut bytes).await.unwrap();
            rig_core::serde_json::from_slice::<Value>(&bytes).unwrap()
        })
        .await
        .unwrap();
        if scenario == 0 {
            let typed: DiscoveryReply = rig_core::serde_json::from_value(reply.clone()).unwrap();
            assert!(matches!(typed, DiscoveryReply::Discovered { .. }));
            assert_eq!(reply["result"]["model"], "refreshed-model");
            assert_eq!(reply["result"]["available"], json!(["chat", "stream"]));
            assert_eq!(
                reply["result"]["declared"],
                json!(["chat", "stream", "tools"])
            );
            assert!(!reply.to_string().contains("credential"));
        } else {
            assert_eq!(reply["kind"], "rejected");
            assert_eq!(
                reply["code"],
                match scenario {
                    4 => "invalid-request",
                    5 | 8 => "invalid-profile",
                    6 => "timeout",
                    _ => "denied",
                }
            );
        }
    }
    task.await.unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(50), model.accept())
            .await
            .is_err()
    );
}
