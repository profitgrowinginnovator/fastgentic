//! The production native loader owns a separate signed-provider kernel and a
//! private, serialized credential slot. It exposes no durable invocation path.
use super::*;
use fastgentic_kernel::artifact::TrustRoots;
#[cfg(unix)]
use fastgentic_kernel::{
    FileGrant, Kernel, Limits, Principal,
    artifact::{Manifest, SignedRelease},
    contracts::{ErrorCode, StepResult},
};
use fastgentic_provider_contracts::identifier;
#[cfg(unix)]
use fastgentic_provider_contracts::key_provider::CONTRACT;
use serde::{Deserialize, Serialize};
#[cfg(unix)]
use std::time::Duration;
use std::{
    collections::{BTreeMap, BTreeSet},
    net::SocketAddr,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KeyPermission {
    Inspect,
    Wrap,
    Unwrap,
    Rewrap,
}
impl KeyPermission {
    #[cfg(any(unix, test))]
    fn name(self) -> &'static str {
        match self {
            Self::Inspect => "inspect",
            Self::Wrap => "wrap",
            Self::Unwrap => "unwrap",
            Self::Rewrap => "rewrap",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyBinding {
    pub transit_name: String,
    pub max_version: u32,
    pub names: BTreeSet<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedKeyBinding {
    pub schema_version: u32,
    pub actor: String,
    pub scope: Scope,
    pub endpoint: SocketAddr,
    pub server_name: String,
    pub keys: BTreeMap<String, KeyBinding>,
    pub operations: BTreeSet<KeyPermission>,
}
impl SignedKeyBinding {
    pub fn validate(&self) -> Result<(), Error> {
        if self.schema_version != 1
            || identifier(&self.actor).is_err()
            || self.scope.validate().is_err()
            || self.keys.is_empty()
            || self.keys.len() > 16
            || self.operations.is_empty()
            || self.endpoint.port() == 0
            || self.endpoint.ip().is_unspecified()
            || self.endpoint.ip().is_multicast()
            || self.server_name.len() > 253
            || rustls::pki_types::ServerName::try_from(self.server_name.clone()).is_err()
        {
            return Err(Error::InvalidInput);
        }
        let mut names = BTreeSet::new();
        for (id, key) in &self.keys {
            if identifier(id).is_err()
                || identifier(&key.transit_name).is_err()
                || key.max_version == 0
                || key.names.len() > 64
                || key.names.iter().any(|name| identifier(name).is_err())
            {
                return Err(Error::InvalidInput);
            }
            names.extend(key.names.iter());
        }
        if names.len() > 64 {
            return Err(Error::Exhausted);
        }
        Ok(())
    }
    #[cfg(any(unix, test))]
    fn scopes(&self) -> BTreeSet<String> {
        let mut scopes: BTreeSet<String> = [
            "invoke:envelope-key".into(),
            "fs:envelope-key".into(),
            format!("tcp:connect:{}", self.endpoint),
        ]
        .into();
        scopes.extend(
            self.operations
                .iter()
                .map(|operation| format!("envelope-key:{}", operation.name())),
        );
        for (id, key) in &self.keys {
            scopes.insert(format!("envelope-key:key:{id}"));
            scopes.extend(
                key.names
                    .iter()
                    .map(|name| format!("envelope-key:record:{name}")),
            );
        }
        scopes
    }
}

impl KeyRoute {
    /// Load only signature-verified, exact-tenant infrastructure. No ordinary
    /// worker, journal or writable guest mount is installed in this kernel.
    #[cfg(unix)]
    pub async fn from_signed_provider(
        roots: TrustRoots,
        artifact: Vec<u8>,
        release: Vec<u8>,
        binding: SignedKeyBinding,
        ca_der: Vec<u8>,
    ) -> Result<Self, Error> {
        use std::os::unix::fs::PermissionsExt;
        binding.validate()?;
        if artifact.len() > 32 * 1024 * 1024
            || release.len() > 65536
            || ca_der.is_empty()
            || ca_der.len() > 65536
        {
            return Err(Error::Exhausted);
        }
        let envelope: SignedRelease =
            serde_json::from_slice(&release).map_err(|_| Error::Integrity)?;
        let manifest: Manifest =
            serde_json::from_str(&envelope.manifest).map_err(|_| Error::Integrity)?;
        if manifest.tenant != binding.scope.tenant
            || manifest.capability != "envelope-key"
            || manifest.contract != CONTRACT
        {
            return Err(Error::Denied);
        }
        let scopes = binding.scopes();
        if !scopes.is_subset(&manifest.max_grants) {
            return Err(Error::Denied);
        }
        let directory = tempfile::tempdir().map_err(|_| Error::Unavailable)?;
        std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700))
            .map_err(|_| Error::Unavailable)?;
        write_private(&directory.path().join("ca.der"), &ca_der)?;
        let config = json!({"schema_version":1,"actor":binding.actor,"scope":binding.scope,"endpoint":binding.endpoint,"server_name":binding.server_name,"keys":binding.keys});
        let config = serde_json::to_vec(&config).map_err(|_| Error::InvalidInput)?;
        if config.len() > 16384 {
            return Err(Error::Exhausted);
        }
        write_private(&directory.path().join("config.json"), &config)?;
        let kernel = Kernel::new(
            roots,
            Limits {
                timeout: Duration::from_secs(10),
                memory: 64 << 20,
                fuel: 600_000_000,
                ..Limits::default()
            },
        )
        .map_err(|_| Error::Unavailable)?;
        kernel
            .register_scoped(
                "envelope-key".into(),
                artifact,
                release,
                vec![FileGrant {
                    scope: "fs:envelope-key".into(),
                    path: directory.path().into(),
                    guest_path: "/binding".into(),
                    read_only: true,
                }],
            )
            .await
            .map_err(|_| Error::Integrity)?;
        let registered = Arc::new(Registered {
            kernel,
            directory,
            principal: Principal {
                actor: binding.actor,
                tenant: binding.scope.tenant.clone(),
                scopes,
            },
            scope: binding.scope,
            keys: binding.keys,
            serial: tokio::sync::Mutex::new(()),
            admission: Arc::new(tokio::sync::Semaphore::new(16)),
        });
        Ok(Self::new(move |request, token| {
            let registered = registered.clone();
            async move { registered.invoke(request, token).await }
        }))
    }
    #[cfg(not(unix))]
    pub async fn from_signed_provider(
        _roots: TrustRoots,
        _artifact: Vec<u8>,
        _release: Vec<u8>,
        _binding: SignedKeyBinding,
        _ca_der: Vec<u8>,
    ) -> Result<Self, Error> {
        Err(Error::UnsupportedPlatform)
    }
}

#[cfg(unix)]
fn write_private(path: &std::path::Path, bytes: &[u8]) -> Result<(), Error> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|_| Error::Unavailable)?;
    file.write_all(bytes).map_err(|_| Error::Unavailable)
}
#[cfg(unix)]
struct Registered {
    kernel: Kernel,
    directory: tempfile::TempDir,
    principal: Principal,
    scope: Scope,
    keys: BTreeMap<String, KeyBinding>,
    serial: tokio::sync::Mutex<()>,
    admission: Arc<tokio::sync::Semaphore>,
}
#[cfg(unix)]
struct Invocation {
    token_file: std::path::PathBuf,
    cancel: tokio_util::sync::CancellationToken,
}
#[cfg(unix)]
impl Drop for Invocation {
    fn drop(&mut self) {
        self.cancel.cancel();
        let _ = std::fs::remove_file(&self.token_file);
    }
}
#[cfg(unix)]
impl Registered {
    async fn invoke(
        &self,
        request: KeyRequest,
        token: Zeroizing<String>,
    ) -> Result<KeyReply, Error> {
        let _admission = self
            .admission
            .clone()
            .try_acquire_owned()
            .map_err(|_| Error::Exhausted)?;
        let _serial = self.serial.lock().await;
        request.validate().map_err(|_| Error::InvalidInput)?;
        let key = self.keys.get(&request.key_id).ok_or(Error::Denied)?;
        if !self
            .principal
            .scopes
            .contains(&format!("envelope-key:{}", request.permission()))
        {
            return Err(Error::Denied);
        }
        if let Some(metadata) = request.metadata()
            && (metadata.scope != self.scope || !key.names.contains(&metadata.name))
        {
            return Err(Error::Denied);
        }
        if token.is_empty()
            || token.len() > 2048
            || !token
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
        {
            return Err(Error::Authentication);
        }
        let invocation = Invocation {
            token_file: self.directory.path().join("token"),
            cancel: Default::default(),
        };
        write_private(&invocation.token_file, token.as_bytes())?;
        let input = serde_json::to_vec(&request).map_err(|_| Error::InvalidInput)?;
        if input.len() > 16384 {
            return Err(Error::Exhausted);
        }
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = format!(
            "native-key-{}",
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        match self
            .kernel
            .invoke(
                self.principal.clone(),
                "envelope-key".into(),
                CONTRACT.into(),
                id,
                input,
                invocation.cancel.clone(),
            )
            .await
        {
            StepResult::Completed(bytes) => {
                serde_json::from_slice(&Zeroizing::new(bytes)).map_err(|_| Error::Integrity)
            }
            StepResult::Failed(failure) => Err(match failure.code {
                ErrorCode::Denied => Error::Denied,
                ErrorCode::InvalidInput | ErrorCode::Incompatible => Error::Integrity,
                ErrorCode::Exhausted => Error::Exhausted,
                _ => Error::Unavailable,
            }),
            _ => Err(Error::Integrity),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deployment_authority_is_explicit_and_bounded() {
        let mut binding = SignedKeyBinding {
            schema_version: 1,
            actor: "native-key-service".into(),
            scope: Scope {
                project: "p".into(),
                environment: "e".into(),
                application: "a".into(),
                tenant: "t".into(),
            },
            endpoint: "127.0.0.1:8200".parse().unwrap(),
            server_name: "localhost".into(),
            keys: [(
                "envelope".into(),
                KeyBinding {
                    transit_name: "envelope".into(),
                    max_version: 1,
                    names: ["model-key".into()].into(),
                },
            )]
            .into(),
            operations: [KeyPermission::Inspect, KeyPermission::Unwrap].into(),
        };
        assert!(binding.validate().is_ok());
        let scopes = binding.scopes();
        assert!(scopes.contains("envelope-key:unwrap"));
        assert!(!scopes.contains("envelope-key:wrap"));
        assert!(!scopes.iter().any(|scope| scope.starts_with("secret:")));
        binding.operations.clear();
        assert_eq!(binding.validate(), Err(Error::InvalidInput));
        binding.operations.insert(KeyPermission::Unwrap);
        binding.endpoint = "0.0.0.0:8200".parse().unwrap();
        assert_eq!(binding.validate(), Err(Error::InvalidInput));
    }
}
