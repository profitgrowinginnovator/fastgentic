//! Operator-owned, read-only signed SQL/identity routes for the native adapter.
//! No SQL text, invocation target, identity projection or authority comes from
//! an application model request. Key operations use their separate native route.
use fastgentic_kernel::{
    FileGrant, Kernel, Limits, Principal,
    artifact::{Manifest, SignedRelease, TrustRoots},
    contracts::{ErrorCode, StepResult},
};
use fastgentic_provider_contracts::{Scope, identifier};
use fastgentic_value_secrets::Error;
use rig_core::{
    serde::{Deserialize, Serialize},
    serde_json::{self, Value},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    net::SocketAddr,
    path::PathBuf,
    time::Duration,
};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Deserialize, Serialize)]
#[serde(crate = "rig_core::serde", deny_unknown_fields)]
pub struct Mount {
    pub path: PathBuf,
    pub guest_path: String,
    pub read_only: bool,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(crate = "rig_core::serde", deny_unknown_fields)]
pub struct ProviderFiles {
    pub artifact: PathBuf,
    pub release: PathBuf,
    pub mounts: Vec<Mount>,
    /// Explicit literal-address egress, still limited by the signed manifest.
    pub connect: BTreeSet<SocketAddr>,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(crate = "rig_core::serde", deny_unknown_fields)]
pub struct Definition {
    pub schema_version: u32,
    pub database_schema_version: u32,
    pub actor: String,
    pub scope: Scope,
    pub handles: BTreeSet<String>,
    /// Configuration key to authorized named model profile.
    pub profiles: BTreeMap<String, String>,
    pub timeout_ms: u32,
    pub sql: ProviderFiles,
    pub identity: ProviderFiles,
}
impl Definition {
    pub fn validate(&self) -> Result<(), Error> {
        if self.schema_version != 1
            || !matches!(self.database_schema_version, 1 | 2)
            || identifier(&self.actor).is_err()
            || self.scope.validate().is_err()
            || self.handles.len() > 16
            || self.profiles.is_empty()
            || self.profiles.len() > 16
            || self.handles.iter().any(|name| identifier(name).is_err())
            || self
                .profiles
                .iter()
                .any(|(key, name)| identifier(key).is_err() || identifier(name).is_err())
            || !(100..=120_000).contains(&self.timeout_ms)
        {
            return Err(Error::InvalidInput);
        }
        for (files, identity) in [(&self.sql, false), (&self.identity, true)] {
            if files.mounts.is_empty()
                || files.mounts.len() > 4
                || files.connect.len() > 4
                || files.connect.iter().any(|address| {
                    address.port() == 0
                        || address.ip().is_unspecified()
                        || address.ip().is_multicast()
                })
            {
                return Err(Error::InvalidInput);
            }
            let mut guests = BTreeSet::new();
            for mount in &files.mounts {
                if !matches!(
                    mount.guest_path.as_str(),
                    "/binding" | "/data" | "/statements"
                ) || !guests.insert(&mount.guest_path)
                    || (identity && (mount.guest_path != "/binding" || !mount.read_only))
                    || (mount.guest_path != "/data" && !mount.read_only)
                {
                    return Err(Error::Denied);
                }
            }
        }
        Ok(())
    }
    fn permissions(&self) -> Result<BTreeSet<String>, Error> {
        let mut permissions = BTreeSet::new();
        for handle in &self.handles {
            permissions.insert(fastgentic_value_secrets::identity::permission(
                &self.scope,
                handle,
            )?);
        }
        for (key, profile) in &self.profiles {
            permissions.insert(
                fastgentic_value_secrets::model::permission(&self.scope, key, profile)
                    .map_err(|_| Error::InvalidInput)?,
            );
        }
        Ok(permissions)
    }
}

/// Native service only. The kernel has no worker, durable journal or write
/// statement grants. A SQL/identity failure cannot select another backend.
pub struct SignedReads {
    kernel: Kernel,
    definition: Definition,
    principal: Principal,
    permissions: BTreeSet<String>,
    admission: tokio::sync::Semaphore,
}
impl SignedReads {
    pub async fn load(roots: TrustRoots, definition: Definition) -> Result<Self, Error> {
        definition.validate()?;
        let permissions = definition.permissions()?;
        let kernel = Kernel::new(
            roots,
            Limits {
                timeout: Duration::from_millis(u64::from(definition.timeout_ms)),
                memory: 64 << 20,
                fuel: 600_000_000,
                ..Limits::default()
            },
        )
        .map_err(|_| Error::Unavailable)?;
        let mut scopes = permissions.clone();
        for (capability, contract, files, required) in [
            (
                "sql",
                "local.sql@1",
                &definition.sql,
                vec![
                    "invoke:sql",
                    "fs:sql",
                    "sql:values_get",
                    "sql:values_revision",
                    "sql:configuration_get",
                ],
            ),
            (
                "identity",
                "local.identity@1",
                &definition.identity,
                vec!["invoke:identity", "fs:identity", "identity:validate"],
            ),
        ] {
            let mut grants: BTreeSet<String> = required.into_iter().map(str::to_owned).collect();
            grants.extend(
                files
                    .connect
                    .iter()
                    .map(|address| format!("tcp:connect:{address}")),
            );
            if capability == "identity" {
                grants.extend(permissions.iter().cloned());
            }
            let artifact = read(&files.artifact, 32 << 20)?;
            let release = read(&files.release, 65536)?;
            let signed: SignedRelease =
                serde_json::from_slice(&release).map_err(|_| Error::Integrity)?;
            let manifest: Manifest =
                serde_json::from_str(&signed.manifest).map_err(|_| Error::Integrity)?;
            if manifest.capability != capability
                || manifest.contract != contract
                || manifest.tenant != definition.scope.tenant
                || !grants.is_subset(&manifest.max_grants)
            {
                return Err(Error::Denied);
            }
            let mounts = files
                .mounts
                .iter()
                .map(|mount| {
                    let path = mount.path.canonicalize().map_err(|_| Error::Unavailable)?;
                    if !path.is_dir() {
                        return Err(Error::InvalidInput);
                    }
                    Ok(FileGrant {
                        scope: format!("fs:{capability}"),
                        path,
                        guest_path: mount.guest_path.clone(),
                        read_only: mount.read_only,
                    })
                })
                .collect::<Result<Vec<_>, Error>>()?;
            kernel
                .register_scoped(capability.into(), artifact, release, mounts)
                .await
                .map_err(|_| Error::Integrity)?;
            scopes.extend(grants);
        }
        Ok(Self {
            kernel,
            principal: Principal {
                actor: definition.actor.clone(),
                tenant: definition.scope.tenant.clone(),
                scopes,
            },
            definition,
            permissions,
            admission: tokio::sync::Semaphore::new(16),
        })
    }
    pub async fn sql(&self, request: Value) -> Result<Value, Error> {
        Self::check_sql(&self.definition, &request)?;
        self.invoke("sql", "local.sql@1", request).await
    }
    fn check_sql(definition: &Definition, request: &Value) -> Result<(), Error> {
        if request.as_object().is_none_or(|fields| fields.len() != 2)
            || request["schema_version"] != definition.database_schema_version
        {
            return Err(Error::InvalidInput);
        }
        let statements = request["statements"]
            .as_array()
            .filter(|values| values.len() == 1)
            .ok_or(Error::Denied)?;
        let query = &statements[0];
        if query.as_object().is_none_or(|fields| fields.len() != 4) || query["read_only"] != true {
            return Err(Error::Denied);
        }
        let parameters = query["parameters"]
            .as_array()
            .filter(|values| values.len() == 1)
            .ok_or(Error::Denied)?;
        let name = parameters[0].as_str().ok_or(Error::Denied)?;
        let expected = match query["statement"].as_str() {
            Some("values_get") if definition.handles.contains(name) => serde_json::json!([
                ["record_revision", "integer"],
                ["value_version", "integer"],
                ["state", "text"],
                ["envelope", "text"]
            ]),
            Some("values_revision") if definition.handles.contains(name) => serde_json::json!([
                ["record_revision", "integer"],
                ["value_version", "integer"],
                ["state", "text"]
            ]),
            Some("configuration_get") if definition.profiles.contains_key(name) => {
                serde_json::json!([
                    ["scope", "text"],
                    ["key", "text"],
                    ["version", "integer"],
                    ["state", "text"],
                    ["record", "text"]
                ])
            }
            _ => return Err(Error::Denied),
        };
        if query["columns"] != expected {
            return Err(Error::Denied);
        }
        Ok(())
    }
    pub async fn authenticate(&self, request: Value) -> Result<Value, Error> {
        #[derive(Deserialize)]
        #[serde(crate = "rig_core::serde", deny_unknown_fields)]
        struct Request {
            op: String,
            scopes: BTreeSet<String>,
        }
        let input: Request =
            serde_json::from_value(request.clone()).map_err(|_| Error::InvalidInput)?;
        if input.op != "authorize"
            || input.scopes.is_empty()
            || !input.scopes.is_subset(&self.permissions)
        {
            return Err(Error::Denied);
        }
        self.invoke("identity", "local.identity@1", request).await
    }
    async fn invoke(&self, target: &str, contract: &str, request: Value) -> Result<Value, Error> {
        let _permit = self.admission.try_acquire().map_err(|_| Error::Exhausted)?;
        let input = serde_json::to_vec(&request).map_err(|_| Error::InvalidInput)?;
        if input.len() > 16384 {
            return Err(Error::Exhausted);
        }
        let cancellation = Cancel(CancellationToken::new());
        match self
            .kernel
            .invoke(
                self.principal.clone(),
                target.into(),
                contract.into(),
                "native-model-read".into(),
                input,
                cancellation.0.clone(),
            )
            .await
        {
            StepResult::Completed(bytes) if bytes.len() <= 32768 => {
                serde_json::from_slice(&bytes).map_err(|_| Error::Integrity)
            }
            StepResult::Failed(failure) => Err(match failure.code {
                ErrorCode::Denied => Error::Denied,
                ErrorCode::Exhausted => Error::Exhausted,
                _ => Error::Unavailable,
            }),
            _ => Err(Error::Integrity),
        }
    }
}
struct Cancel(CancellationToken);
impl Drop for Cancel {
    fn drop(&mut self) {
        self.0.cancel();
    }
}
fn read(path: &std::path::Path, bound: u64) -> Result<Vec<u8>, Error> {
    let file = std::fs::File::open(path).map_err(|_| Error::Unavailable)?;
    if !file.metadata().map_err(|_| Error::Unavailable)?.is_file() {
        return Err(Error::InvalidInput);
    }
    let mut bytes = Vec::new();
    file.take(bound + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Unavailable)?;
    if bytes.len() as u64 > bound {
        return Err(Error::Exhausted);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn definition() -> Definition {
        let files = ProviderFiles {
            artifact: "provider.wasm".into(),
            release: "provider.release.json".into(),
            mounts: vec![Mount {
                path: "private".into(),
                guest_path: "/binding".into(),
                read_only: true,
            }],
            connect: ["127.0.0.1:8200".parse().unwrap()].into(),
        };
        Definition {
            schema_version: 1,
            database_schema_version: 2,
            actor: "native-model".into(),
            scope: Scope {
                project: "p".into(),
                environment: "production".into(),
                application: "a".into(),
                tenant: "t".into(),
            },
            handles: ["model-key".into()].into(),
            profiles: [("model.review".into(), "review".into())].into(),
            timeout_ms: 1000,
            sql: files.clone(),
            identity: files,
        }
    }
    #[test]
    fn reads_allow_only_exact_bound_handles_keys_and_projections() {
        let definition = definition();
        definition.validate().unwrap();
        let mut request = serde_json::json!({"schema_version":2,"statements":[{"statement":"values_get","parameters":["model-key"],"read_only":true,"columns":[["record_revision","integer"],["value_version","integer"],["state","text"],["envelope","text"]]}]});
        SignedReads::check_sql(&definition, &request).unwrap();
        request["statements"][0]["parameters"][0] = "unrelated-key".into();
        assert_eq!(
            SignedReads::check_sql(&definition, &request),
            Err(Error::Denied)
        );
        request["statements"][0]["parameters"][0] = "model-key".into();
        request["statements"][0]["read_only"] = false.into();
        assert_eq!(
            SignedReads::check_sql(&definition, &request),
            Err(Error::Denied)
        );
        request["statements"][0]["read_only"] = true.into();
        request["statements"][0]["statement"] = "values_change".into();
        assert_eq!(
            SignedReads::check_sql(&definition, &request),
            Err(Error::Denied)
        );
        request["statements"][0]["statement"] = "values_get".into();
        request["statements"][0]["columns"][0][0] = "unexpected".into();
        assert_eq!(
            SignedReads::check_sql(&definition, &request),
            Err(Error::Denied)
        );
        request["migrate_to"] = 3.into();
        assert_eq!(
            SignedReads::check_sql(&definition, &request),
            Err(Error::InvalidInput)
        );
    }
    #[test]
    fn identity_mounts_and_runtime_authority_cannot_enable_admin_or_signing() {
        let mut definition = definition();
        let permissions = definition.permissions().unwrap();
        assert_eq!(permissions.len(), 2);
        assert!(
            permissions
                .iter()
                .all(|permission| permission.starts_with("value-secret:read:")
                    || permission.starts_with("model-profile:read:"))
        );
        definition.identity.mounts[0].read_only = false;
        assert_eq!(definition.validate(), Err(Error::Denied));
        definition.identity.mounts[0].read_only = true;
        definition.identity.mounts[0].guest_path = "/data".into();
        assert_eq!(definition.validate(), Err(Error::Denied));
        definition.identity.mounts[0].guest_path = "/binding".into();
        definition.sql.connect = ["0.0.0.0:8200".parse().unwrap()].into();
        assert_eq!(definition.validate(), Err(Error::InvalidInput));
    }
}
