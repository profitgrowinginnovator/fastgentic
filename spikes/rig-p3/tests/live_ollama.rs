//! Real local inference; this explicit test owns an isolated pinned daemon.
#![cfg(all(feature = "http-tls", unix))]
use fastgentic_provider_contracts::{
    Scope,
    model::{Capability, ChatRequest, Grant, Profile, Provider},
};
use fastgentic_rig_p3_probe::native::{Endpoint, chat};
use std::{
    os::unix::process::CommandExt,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
struct Daemon(Child);
impl Drop for Daemon {
    fn drop(&mut self) {
        // The process group was created solely for this fixture. Never address
        // another daemon or infer ownership from a well-known listening port.
        let group = format!("-{}", self.0.id());
        let _ = Command::new("/bin/kill")
            .args(["-TERM", &group])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let deadline = Instant::now() + Duration::from_secs(5);
        while self.0.try_wait().ok().flatten().is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = Command::new("/bin/kill")
            .args(["-KILL", &group])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = self.0.wait();
    }
}
#[tokio::test]
#[ignore = "requires actual pinned Ollama executable and verified Gemma3 cache"]
async fn actual_local_gemma_inference_uses_the_rig_ollama_profile() {
    let executable =
        std::env::var_os("FASTGENTIC_TEST_OLLAMA").expect("pinned executable required");
    let models = std::env::var_os("FASTGENTIC_TEST_MODELS").expect("verified model cache required");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let child = Command::new(executable)
        .arg("serve")
        .process_group(0)
        .env("OLLAMA_HOST", address.to_string())
        .env("OLLAMA_MODELS", models)
        .env("OLLAMA_KEEP_ALIVE", "0")
        .env("OLLAMA_NUM_PARALLEL", "1")
        .env("OLLAMA_MAX_LOADED_MODELS", "1")
        .env("OLLAMA_CONTEXT_LENGTH", "1024")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut daemon = Daemon(child);
    let started = Instant::now();
    loop {
        assert!(
            daemon.0.try_wait().unwrap().is_none(),
            "owned daemon exited"
        );
        if std::net::TcpStream::connect(address).is_ok() {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(30));
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let scope = Scope {
        project: "fixture".into(),
        environment: "local".into(),
        application: "review".into(),
        tenant: "acme".into(),
    };
    let profile = Profile {
        schema_version: 1,
        name: "local-gemma".into(),
        scope: scope.clone(),
        provider: Provider::Ollama,
        model: "gemma3:latest".into(),
        endpoint_binding: "owned-daemon".into(),
        secret_reference: None,
        embedding: None,
        capabilities: [Capability::Chat].into(),
        max_output_tokens: 128,
        timeout_ms: 60000,
    };
    let grant = Grant {
        actor: "fixture-worker".into(),
        scope: scope.clone(),
        profiles: [profile.name.clone()].into(),
        capabilities: [Capability::Chat].into(),
        secret_handles: Default::default(),
    };
    let endpoint = Endpoint::new(
        "owned-daemon",
        &format!("http://{address}"),
        &[format!("http://{address}")].into(),
        true,
    )
    .unwrap();
    let response = chat(
        &profile,
        &grant,
        "fixture-worker",
        &scope,
        &ChatRequest {
            schema_version: 1,
            profile: profile.name.clone(),
            prompt: "Reply with one short greeting.".into(),
            max_output_tokens: 64,
        },
        &endpoint,
        |_| panic!("local inference must not request a credential"),
    )
    .await
    .unwrap();
    assert!(!response.text.trim().is_empty());
    assert!(
        response
            .usage
            .output_tokens
            .is_some_and(|tokens| tokens > 0)
    );
    assert_eq!(response.provider, Provider::Ollama);
    println!(
        "actual pinned local Gemma inference through genuine Rig Ollama passed; output_tokens={:?}",
        response.usage.output_tokens
    );
    drop(daemon);
    assert!(
        std::net::TcpStream::connect(address).is_err(),
        "owned listener remained alive"
    );
}
