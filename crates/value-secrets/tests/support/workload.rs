//! Genuine signed JWTs verified by the real disposable Vault JWT auth plugin.
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use ed25519_dalek::{Signer, SigningKey};
use fastgentic_provider_contracts::value_secrets::Metadata;
use fastgentic_value_secrets::{Envelope, Error, Grant, VaultTransit, workload::JwtLogin};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::json;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use zeroize::Zeroizing;

fn assertion(key: &SigningKey, subject: &str) -> Zeroizing<String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"EdDSA","typ":"JWT"}"#);
    let claims=URL_SAFE_NO_PAD.encode(json!({"iss":"https://fixture.invalid","sub":subject,"aud":"fastgentic-values","iat":now,"nbf":now-1,"exp":now+60}).to_string());
    let unsigned = Zeroizing::new(format!("{header}.{claims}"));
    let signature = key.sign(unsigned.as_bytes());
    Zeroizing::new(format!(
        "{}.{sig}",
        unsigned.as_str(),
        sig = URL_SAFE_NO_PAD.encode(signature.to_bytes())
    ))
}

pub struct Fixture {
    key: SigningKey,
    pub binding: JwtLogin,
    projection: tempfile::TempDir,
    source: fastgentic_value_secrets::workload::ProjectedAssertion,
}
impl Fixture {
    pub fn assertion(&self) -> Zeroizing<String> {
        use std::io::Write;
        let token = assertion(&self.key, "fixture-model");
        let mut next = tempfile::NamedTempFile::new_in(self.projection.path()).unwrap();
        next.write_all(token.as_bytes()).unwrap();
        next.persist(self.projection.path().join("assertion.jwt"))
            .unwrap();
        self.source.read().unwrap()
    }
}

pub async fn qualify(
    client: &reqwest::Client,
    base: &str,
    root: &str,
    values: (&VaultTransit, &Grant, &Metadata, &Envelope),
) -> Fixture {
    let (provider, grant, metadata, envelope) = values;
    let mut seed = Zeroizing::new([0u8; 32]);
    SystemRandom::new().fill(&mut *seed).unwrap();
    let key = SigningKey::from_bytes(&seed);
    let mut der = hex::decode("302a300506032b6570032100").unwrap();
    der.extend_from_slice(key.verifying_key().as_bytes());
    let pem = format!(
        "-----BEGIN PUBLIC KEY-----\n{}\n-----END PUBLIC KEY-----\n",
        STANDARD.encode(der)
    );
    super::admin(
        client,
        base,
        root,
        "sys/auth/workload",
        json!({"type":"jwt"}),
    )
    .await;
    super::admin(client,base,root,"auth/workload/config",json!({"jwt_validation_pubkeys":[pem],"bound_issuer":"https://fixture.invalid","jwt_supported_algs":["EdDSA"]})).await;
    super::admin(client,base,root,"sys/policies/acl/fixture-workload",json!({"policy":"path \"transit/keys/envelope\" { capabilities = [\"read\"] }\npath \"transit/decrypt/envelope\" { capabilities = [\"update\"] }"})).await;
    super::admin(client,base,root,"auth/workload/role/model-runtime",json!({"role_type":"jwt","user_claim":"sub","bound_subject":"fixture-model","bound_audiences":["fastgentic-values"],"token_policies":["fixture-workload"],"token_no_default_policy":true,"token_ttl":2,"token_max_ttl":2,"token_explicit_max_ttl":2})).await;
    let binding = JwtLogin::new("workload", "model-runtime", 2).unwrap();
    assert!(matches!(
        provider
            .open_with_workload(
                (grant, "foreign"),
                (metadata, envelope),
                &binding,
                || async { panic!("denied read requested assertion") }
            )
            .await,
        Err(Error::Denied)
    ));
    assert!(matches!(
        provider
            .authenticate_jwt(&binding, assertion(&key, "wrong-subject"))
            .await,
        Err(Error::Authentication)
    ));
    let wrong_key = SigningKey::from_bytes(&[17; 32]);
    assert!(matches!(
        provider
            .authenticate_jwt(&binding, assertion(&wrong_key, "fixture-model"))
            .await,
        Err(Error::Authentication)
    ));
    let session = provider
        .authenticate_jwt(&binding, assertion(&key, "fixture-model"))
        .await
        .unwrap();
    let opened = provider
        .open(grant, "native-model", metadata, envelope, || {
            session.token()
        })
        .await
        .unwrap();
    assert!(opened.as_slice() == b"fictional-envelope-value-not-a-production-credential");
    super::admin(
        client,
        base,
        root,
        "auth/token/revoke",
        json!({"token":session.token().unwrap().as_str()}),
    )
    .await;
    assert!(matches!(
        provider
            .open(grant, "native-model", metadata, envelope, || session
                .token())
            .await,
        Err(Error::Denied)
    ));
    let expiring = provider
        .authenticate_jwt(&binding, assertion(&key, "fixture-model"))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(2100)).await;
    assert!(matches!(expiring.token(), Err(Error::Authentication)));
    let opened = provider
        .open_with_workload(
            (grant, "native-model"),
            (metadata, envelope),
            &binding,
            || async { Ok(assertion(&key, "fixture-model")) },
        )
        .await
        .unwrap();
    assert!(opened.as_slice() == b"fictional-envelope-value-not-a-production-credential");
    let blocked = JwtLogin::new("workload", "missing-role", 2).unwrap();
    assert!(matches!(
        provider
            .open_with_workload(
                (grant, "native-model"),
                (metadata, envelope),
                &blocked,
                || async { Ok(assertion(&key, "fixture-model")) }
            )
            .await,
        Err(Error::Authentication)
    ));
    println!(
        "real TLS Vault JWT: signature/subject validation, scoped unwrap, denied-before-assertion, token revocation, conservative expiry and fresh-assertion reauthentication passed; no static runtime Vault token or session cache"
    );
    let projection = tempfile::tempdir().unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(projection.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let source = fastgentic_value_secrets::workload::ProjectedAssertion::new(
        projection.path(),
        std::path::Path::new("assertion.jwt"),
    )
    .unwrap();
    Fixture {
        key,
        binding,
        projection,
        source,
    }
}
