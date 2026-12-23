//! Opt-in admission benchmark against the offline signed kernel fixture.
//! The synthetic signer here has no authority outside the test deployment.
use super::*;
use ed25519_dalek::{Signer, SigningKey};
use fastgentic_host::{HostOperation, ResidentHost};
use fastgentic_kernel::artifact::{Manifest, SignedRelease};
use std::time::Instant;

async fn probe(host: &ResidentHost, test: &str) -> std::result::Result<Vec<u8>, String> {
    host.dispatch(
        "local-test",
        HostOperation::Run {
            route: "echo".into(),
            contract: "example.echo@1".into(),
            input: serde_json::to_vec(&json!({"test":test})).unwrap(),
            idempotency_key: None,
        },
    )
    .await
}

#[tokio::test]
#[ignore = "requires create_offline_cli_fixture_and_export_definition and quiet timing host"]
async fn signed_watch_admission() -> Result<()> {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/pr-02");
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let directory = root.join("versions");
    private_dir(&directory)?;
    let deployment = root.join("deployment.json");
    let mut config = read(fixture.join("deployment.json"))?;
    config["application_registry"] = json!("versions");
    write(&deployment, &config)?;
    for name in ["fixture.wasm", "fixture.release.json"] {
        fs::copy(fixture.join(name), root.join(name))?;
    }
    let mut bytes = fs::read(root.join("fixture.wasm"))?;
    let original = sha(&bytes);
    let selection = json!({"active":original,"retained":[original],"release_digests":{}});
    let baseline =
        json!({"schema":1,"revision":1,"state_schema_version":1,"routes":{"echo":selection}});
    write(directory.join("active.json"), &baseline)?;

    // Distinct signed bytes and a narrower grant make the active version
    // observable through nested dispatch, even when both echo probes pass.
    bytes.extend_from_slice(&[0, 2, 1, b'x']);
    let changed = sha(&bytes);
    let mut envelope: SignedRelease =
        serde_json::from_slice(&fs::read(root.join("fixture.release.json"))?)?;
    let mut manifest: Manifest = serde_json::from_str(&envelope.manifest)?;
    manifest.sha256 = changed.clone();
    manifest.max_grants.remove("invoke:echo");
    envelope.manifest = serde_json::to_string(&manifest)?;
    envelope.signature = hex::encode(
        SigningKey::from_bytes(&[7; 32])
            .sign(envelope.manifest.as_bytes())
            .to_bytes(),
    );
    let signed = serde_json::to_vec(&envelope)?;
    let hash = sha(&signed);
    let objects = directory.join("objects").join(&changed);
    private_dir(&objects)?;
    immutable(&objects.join("application.wasm"), &bytes)?;
    immutable(
        &objects.join(format!("{}-{hash}.json", sha(b"echo"))),
        &signed,
    )?;
    let hashes = BTreeMap::from([("echo".into(), hash)]);
    let host = ResidentHost::load(&deployment).await?;
    let candidate = root.join("candidate.json");
    let identity = json!({"actor":"alice","tenant":"acme"});
    let mut results = Vec::new();
    for (mode, count, source) in [("fresh", 5, None), ("shared", 30, Some(&host))] {
        for _ in 0..count {
            let mut index = current(&directory)?;
            let revoked = index["routes"]["echo"]["active"] == original;
            let target = if revoked { &changed } else { &original };
            let revision = select(&mut index, target, Some(&hashes))?;
            write(&candidate, &index)?;
            let start = Instant::now();
            let receipt = site::activate_if(
                &deployment,
                &candidate,
                revision,
                source,
                |_| Ok(None),
                || true,
            )
            .await?;
            let approved = start.elapsed().as_nanos();
            let output = probe(&host, "identity").await?;
            let ready = start.elapsed().as_nanos();
            assert_eq!(serde_json::from_slice::<Value>(&output)?, identity);
            assert_eq!(receipt["revision"], revision + 1);
            let nested = probe(&host, "dispatch").await;
            if revoked {
                assert!(nested.unwrap_err().to_lowercase().contains("denied"));
            } else {
                assert_eq!(serde_json::from_slice::<Value>(&nested?)?, identity);
            }
            let metrics = host.runtime_metrics().await;
            assert_eq!(metrics.preparations, 2);
            results.push(
                json!({"mode":mode,"revision":revision+1,"active":target,"approval_ns":approved,
                "ready_ns":ready,"resident":metrics}),
            );
        }
    }
    let revision = current(&directory)?["revision"].as_u64().unwrap();
    let mut index = current(&directory)?;
    select(&mut index, &original, None)?;
    write(&candidate, &index)?;
    assert!(
        site::activate_if(
            &deployment,
            &candidate,
            revision,
            Some(&host),
            |_| Ok(None),
            || false
        )
        .await
        .is_err()
    );
    assert!(
        site::activate_if(
            &deployment,
            &candidate,
            revision - 1,
            Some(&host),
            |_| Ok(None),
            || true
        )
        .await
        .is_err()
    );
    assert_eq!(current(&directory)?["revision"], revision);
    assert!(
        probe(&host, "dispatch")
            .await
            .unwrap_err()
            .to_lowercase()
            .contains("denied")
    );
    println!(
        "ADMISSION {}",
        json!({"original":original,"changed":changed,"samples":results})
    );
    Ok(())
}
