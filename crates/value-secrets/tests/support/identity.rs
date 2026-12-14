//! Real Vault OIDC session and unchanged signed P3 identity provider.
use ed25519_dalek::SigningKey;
use fastgentic_kernel::{
    FileGrant, Kernel, Limits, Principal,
    artifact::TrustRoot,
    contracts::{ErrorCode, StepResult},
};
use fastgentic_provider_contracts::{Scope, value_secrets::Metadata};
use fastgentic_value_secrets::{Error, identity::permission};
use rustls::pki_types::{CertificateDer, pem::PemObject};
use serde_json::{Value, json};
use std::{io::Write, net::SocketAddr, time::Duration};
use zeroize::Zeroizing;

pub struct Identity<'a> {
    kernel: Kernel,
    principal: Principal,
    files: tempfile::TempDir,
    client: &'a reqwest::Client,
    base: &'a str,
    root: &'a str,
    session: Zeroizing<String>,
    scope: Scope,
    name: String,
}
fn write(directory: &std::path::Path, name: &str, bytes: &[u8]) {
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(directory.join(name))
        .unwrap();
    file.write_all(bytes).unwrap();
    file.sync_all().unwrap();
}
impl<'a> Identity<'a> {
    pub async fn new(
        client: &'a reqwest::Client,
        base: &'a str,
        root: &'a str,
        ca: &[u8],
        address: SocketAddr,
        metadata: &Metadata,
    ) -> Self {
        super::admin(
            client,
            base,
            root,
            "identity/oidc/config",
            json!({"issuer":base}),
        )
        .await;
        super::admin(
            client,
            base,
            root,
            "identity/oidc/key/fastgentic-values",
            json!({"allowed_client_ids":"*","algorithm":"EdDSA"}),
        )
        .await;
        let scope = metadata.scope.clone();
        let name = metadata.name.clone();
        let required = permission(&scope, &name).unwrap();
        let model_permission =
            fastgentic_value_secrets::model::permission(&scope, "model.review", "review").unwrap();
        let admin_permissions: Vec<String> = [
            fastgentic_provider_contracts::value_secrets::AdminOperation::Add,
            fastgentic_provider_contracts::value_secrets::AdminOperation::Update,
            fastgentic_provider_contracts::value_secrets::AdminOperation::Remove,
            fastgentic_provider_contracts::value_secrets::AdminOperation::List,
        ]
        .into_iter()
        .map(|operation| {
            fastgentic_value_secrets::identity::admin_permission(&scope, &name, operation).unwrap()
        })
        .collect();
        let max_grants: Vec<String> = [required.clone(), model_permission.clone()]
            .into_iter()
            .chain(admin_permissions.iter().cloned())
            .collect();
        let actor = "native-secret-service";
        let template =
            json!({"tenant":scope.tenant,"actor":actor,"grants":[required,model_permission]})
                .to_string();
        super::admin(
            client,
            base,
            root,
            "identity/oidc/role/fastgentic-values",
            json!({"key":"fastgentic-values","ttl":"300s","template":template}),
        )
        .await;
        super::admin(
            client,
            base,
            root,
            "sys/auth/userpass",
            json!({"type":"userpass"}),
        )
        .await;
        super::admin(client,base,root,"sys/policies/acl/fixture-identity",json!({"policy":"path \"identity/oidc/token/fastgentic-values\" { capabilities = [\"read\"] }\npath \"identity/oidc/introspect\" { capabilities = [\"update\"] }"})).await;
        use ring::rand::SecureRandom;
        let mut random = [0; 32];
        ring::rand::SystemRandom::new().fill(&mut random).unwrap();
        let password = Zeroizing::new(hex::encode(random));
        super::admin(client,base,root,"auth/userpass/users/runtime",json!({"password":password.as_str(),"token_policies":"fixture-identity","token_ttl":"300s"})).await;
        let login = super::admin(
            client,
            base,
            "",
            "auth/userpass/login/runtime",
            json!({"password":password.as_str()}),
        )
        .await;
        let session = Zeroizing::new(login["auth"]["client_token"].as_str().unwrap().to_owned());
        let subject = login["auth"]["entity_id"].as_str().unwrap();
        let role: Value = client
            .get(format!("{base}/v1/identity/oidc/role/fastgentic-values"))
            .header("X-Vault-Token", root)
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        let files = tempfile::tempdir().unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(files.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        write(files.path(), "session", session.as_bytes());
        write(
            files.path(),
            "ca.der",
            CertificateDer::from_pem_slice(ca).unwrap().as_ref(),
        );
        write(files.path(),"config.json",json!({"endpoint":address,"server_name":"localhost","issuer":format!("{base}/v1/identity/oidc"),"audience":role["data"]["client_id"],"subject":subject,"actor":actor,"tenant":scope.tenant,"max_grants":max_grants}).to_string().as_bytes());
        let key = SigningKey::from_bytes(&[93; 32]);
        let kernel = Kernel::new(
            [(
                "fixture".into(),
                TrustRoot {
                    key: key.verifying_key(),
                    valid_until_unix_ms: 4102444800000,
                    revoked: false,
                },
            )]
            .into(),
            Limits {
                timeout: Duration::from_secs(40),
                fuel: 600_000_000,
                memory: 32 << 20,
                ..Limits::default()
            },
        )
        .unwrap();
        let mut scopes: std::collections::BTreeSet<String> = [
            "invoke:identity".into(),
            "identity:validate".into(),
            "fs:identity".into(),
            format!("tcp:connect:{address}"),
            required,
            model_permission,
        ]
        .into();
        scopes.extend(admin_permissions);
        super::signed_sql::register(
            &kernel,
            &key,
            &scope.tenant,
            ("identity", "local.identity@1"),
            std::fs::read(
                std::env::var_os("FASTGENTIC_IDENTITY_WASM")
                    .expect("actual unchanged signed P3 identity component required"),
            )
            .unwrap(),
            vec![FileGrant {
                scope: "fs:identity".into(),
                path: files.path().into(),
                guest_path: "/binding".into(),
                read_only: true,
            }],
            scopes.clone(),
        )
        .await;
        let identity = Self {
            kernel,
            principal: Principal {
                actor: actor.into(),
                tenant: scope.tenant.clone(),
                scopes,
            },
            files,
            client,
            base,
            root,
            session,
            scope,
            name,
        };
        let required = permission(&identity.scope, &identity.name).unwrap();
        let model_permission =
            fastgentic_value_secrets::model::permission(&identity.scope, "model.review", "review")
                .unwrap();
        identity.issue(&[required, model_permission], 300).await;
        identity
    }
    async fn issue(&self, expected_permissions: &[String], expected_ttl: u64) {
        let reply: Value = self
            .client
            .get(format!(
                "{}/v1/identity/oidc/token/fastgentic-values",
                self.base
            ))
            .header("X-Vault-Token", self.session.as_str())
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        let token = Zeroizing::new(reply["data"]["token"].as_str().unwrap().to_owned());
        // Check the actual issuer result, not just the successful role-update
        // HTTP status. This catches stale claims/lease settings at their source.
        use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
        let claims = Zeroizing::new(
            URL_SAFE_NO_PAD
                .decode(token.split('.').nth(1).unwrap())
                .unwrap(),
        );
        let claims: Value = serde_json::from_slice(&claims).unwrap();
        let grants = claims["grants"].as_array().unwrap();
        assert!(
            grants.len() == expected_permissions.len()
                && expected_permissions.iter().all(|permission| grants
                    .iter()
                    .any(|grant| grant.as_str() == Some(permission.as_str()))),
            "issuer returned stale or unexpected fixture permissions"
        );
        assert!(
            claims["exp"]
                .as_u64()
                .unwrap()
                .checked_sub(claims["iat"].as_u64().unwrap())
                == Some(expected_ttl),
            "issuer returned stale fixture TTL"
        );
        write(self.files.path(), "id-token", token.as_bytes());
    }
    pub async fn lifetime(&self, ttl: &str) {
        let required = permission(&self.scope, &self.name).unwrap();
        let model_permission =
            fastgentic_value_secrets::model::permission(&self.scope, "model.review", "review")
                .unwrap();
        let template =
            json!({"tenant":self.scope.tenant,"actor":self.principal.actor,"grants":[required,model_permission]})
                .to_string();
        super::admin(
            self.client,
            self.base,
            self.root,
            "identity/oidc/role/fastgentic-values",
            json!({"key":"fastgentic-values","ttl":ttl,"template":template}),
        )
        .await;
        let seconds = ttl.strip_suffix('s').unwrap().parse().unwrap();
        self.issue(&[required, model_permission], seconds).await;
    }
    pub async fn revoke(&self) {
        super::admin(
            self.client,
            self.base,
            self.root,
            "auth/token/revoke",
            json!({"token":self.session.as_str()}),
        )
        .await;
    }
    pub async fn permissions(&self, permissions: &[String]) {
        let template =
            json!({"tenant":self.scope.tenant,"actor":self.principal.actor,"grants":permissions})
                .to_string();
        super::admin(
            self.client,
            self.base,
            self.root,
            "identity/oidc/role/fastgentic-values",
            json!({"key":"fastgentic-values","ttl":"300s","template":template}),
        )
        .await;
        self.issue(permissions, 300).await;
    }
    pub async fn authorize(&self, request: Value) -> Result<Value, Error> {
        let requested = request["scopes"].as_array().cloned().unwrap_or_default();
        match self
            .kernel
            .invoke(
                self.principal.clone(),
                "identity".into(),
                "local.identity@1".into(),
                "native-identity-check".into(),
                request.to_string().into_bytes(),
                Default::default(),
            )
            .await
        {
            StepResult::Completed(bytes) => {
                let reply: Value = serde_json::from_slice(&bytes).map_err(|_| Error::Integrity)?;
                let granted = reply["scopes"].as_array().cloned().unwrap_or_default();
                if requested.iter().any(|scope| !granted.contains(scope)) {
                    eprintln!(
                        "identity fixture: requested authority absent from verified projection (requested={}, granted={})",
                        requested.len(),
                        granted.len()
                    );
                }
                Ok(reply)
            }
            StepResult::Failed(f) if f.code == ErrorCode::Denied => Err(Error::Denied),
            _ => Err(Error::Unavailable),
        }
    }
}
