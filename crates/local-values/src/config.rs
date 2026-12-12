//! Concrete owner-only development configuration, with shared defaults and
//! explicitly scoped overrides. Secret storage remains a separate namespace.
use crate::Error;
#[cfg(unix)]
use crate::private_fs::Directory;
use fastgentic_provider_contracts::{
    ConfigRecord, ConfigScope, Resolution, RuntimeConfigGrant, Scope,
    config_admin::{Grant, Mutation, Operation, next_record},
    resolve_config,
};
use std::{collections::BTreeMap, path::Path};

pub struct LocalConfiguration {
    scope: Scope,
    ignored: bool,
    #[cfg(unix)]
    layers: Vec<(ConfigScope, Directory)>,
    #[cfg(unix)]
    cache: std::sync::Mutex<ConfigurationCache>,
}
impl LocalConfiguration {
    pub fn open_development(project: &Path, scope: Scope) -> Result<Self, Error> {
        scope.validate()?;
        if matches!(
            scope.environment.to_ascii_lowercase().as_str(),
            "prod" | "production" | "staging"
        ) {
            return Err(Error::ProductionForbidden);
        }
        #[cfg(unix)]
        {
            let (root, ignored) = Directory::development(project)?;
            let configuration = root.child(&scope.project)?.child("configuration")?;
            let platform = configuration.child("platform")?;
            let environment = configuration
                .child("environments")?
                .child(&scope.environment)?;
            let application = environment
                .child("applications")?
                .child(&scope.application)?;
            let tenant = application.child("tenants")?.child(&scope.tenant)?;
            let layers = vec![
                (
                    ConfigScope::Platform {
                        project: scope.project.clone(),
                    },
                    platform,
                ),
                (
                    ConfigScope::Environment {
                        project: scope.project.clone(),
                        environment: scope.environment.clone(),
                    },
                    environment,
                ),
                (
                    ConfigScope::Application {
                        project: scope.project.clone(),
                        environment: scope.environment.clone(),
                        application: scope.application.clone(),
                    },
                    application,
                ),
                (
                    ConfigScope::TenantApplication {
                        project: scope.project.clone(),
                        environment: scope.environment.clone(),
                        application: scope.application.clone(),
                        tenant: scope.tenant.clone(),
                    },
                    tenant,
                ),
            ];
            Ok(Self {
                scope,
                ignored,
                layers,
                cache: std::sync::Mutex::new(ConfigurationCache::default()),
            })
        }
        #[cfg(not(unix))]
        {
            let _ = project;
            Err(Error::UnsupportedPlatform)
        }
    }
    pub fn ignored_by_local_rule(&self) -> bool {
        self.ignored
    }
    #[cfg(unix)]
    fn records(
        &self,
        scope: &ConfigScope,
        directory: &Directory,
    ) -> Result<BTreeMap<String, ConfigRecord>, Error> {
        let records: BTreeMap<String, ConfigRecord> = directory.read_env("config.env")?;
        for (key, record) in &records {
            if record.scope != *scope
                || record.key != *key
                || record.version == 0
                || record.schema_version != 1
            {
                return Err(Error::Corrupt);
            }
            let grant = RuntimeConfigGrant {
                scope: self.scope.clone(),
                allowed_keys: [key.clone()].into(),
            };
            resolve_config(&grant, &self.scope, key, std::slice::from_ref(record))?;
        }
        Ok(records)
    }
    pub fn mutate(
        &self,
        grant: &Grant,
        actor: &str,
        mutation: &Mutation,
    ) -> Result<ConfigRecord, Error> {
        let operation = match mutation.change {
            fastgentic_provider_contracts::config_admin::Change::Add { .. } => Operation::Add,
            fastgentic_provider_contracts::config_admin::Change::Update { .. } => Operation::Update,
            fastgentic_provider_contracts::config_admin::Change::Remove => Operation::Remove,
        };
        grant.authorize(actor, &mutation.scope, &mutation.key, operation)?;
        #[cfg(unix)]
        {
            let (scope, directory) = self
                .layers
                .iter()
                .find(|(scope, _)| *scope == mutation.scope)
                .ok_or(Error::Denied)?;
            let _lock = directory.lock()?;
            self.cache.lock().map_err(|_| Error::Io)?.clear();
            let mut records = self.records(scope, directory)?;
            let record = next_record(
                grant,
                actor,
                &self.scope,
                mutation,
                records.get(&mutation.key),
            )?;
            if records.len() >= 256 && !records.contains_key(&mutation.key) {
                return Err(Error::Exhausted);
            }
            records.insert(mutation.key.clone(), record.clone());
            directory.write_env("config.env", &records)?;
            Ok(record)
        }
        #[cfg(not(unix))]
        {
            Err(Error::UnsupportedPlatform)
        }
    }
    pub fn resolve(&self, grant: &RuntimeConfigGrant, key: &str) -> Result<Resolution, Error> {
        if grant.scope != self.scope || !grant.allowed_keys.contains(key) {
            return Err(Error::Denied);
        }
        #[cfg(unix)]
        {
            // All layers are locked in the same order before any records are
            // read, giving resolution one consistent view across overrides.
            let _locks = self
                .layers
                .iter()
                .map(|(_, directory)| directory.lock())
                .collect::<Result<Vec<_>, _>>()?;
            let stamps = self
                .layers
                .iter()
                .map(|(_, directory)| directory.stamp("config.env"))
                .collect::<Result<Vec<_>, _>>()?;
            let mut cache = self.cache.lock().map_err(|_| Error::Io)?;
            cache.observe(stamps);
            if let Some(value) = cache.get(key) {
                return Ok(value);
            }
            let mut records = Vec::new();
            for (scope, directory) in &self.layers {
                records.extend(self.records(scope, directory)?.into_values());
            }
            let resolution = resolve_config(grant, &self.scope, key, &records)?;
            cache.insert(key, &resolution);
            Ok(resolution)
        }
        #[cfg(not(unix))]
        {
            Err(Error::UnsupportedPlatform)
        }
    }
    /// Native operator projection; workers use resolve with an independent grant.
    pub fn operator_list(&self, selected: &ConfigScope) -> Result<Vec<ConfigRecord>, Error> {
        #[cfg(unix)]
        {
            let (scope, directory) = self
                .layers
                .iter()
                .find(|(scope, _)| scope == selected)
                .ok_or(Error::Denied)?;
            let _lock = directory.lock()?;
            Ok(self.records(scope, directory)?.into_values().collect())
        }
        #[cfg(not(unix))]
        {
            let _ = selected;
            Err(Error::UnsupportedPlatform)
        }
    }
}

#[cfg(unix)]
#[derive(Default)]
struct ConfigurationCache {
    stamps: Vec<Option<[u64; 7]>>,
    entries: BTreeMap<String, (std::time::Instant, Resolution)>,
}
#[cfg(unix)]
impl ConfigurationCache {
    fn clear(&mut self) {
        self.entries.clear();
        self.stamps.clear();
    }
    fn observe(&mut self, stamps: Vec<Option<[u64; 7]>>) {
        if self.stamps != stamps {
            self.clear();
        }
        self.stamps = stamps;
        self.entries
            .retain(|_, (at, _)| at.elapsed() < std::time::Duration::from_secs(1));
    }
    fn get(&self, key: &str) -> Option<Resolution> {
        self.entries
            .get(key)
            .filter(|(at, _)| at.elapsed() < std::time::Duration::from_secs(1))
            .map(|(_, resolution)| resolution.clone())
    }
    fn insert(&mut self, key: &str, resolution: &Resolution) {
        // Never retain oversized externally edited values: at most 32 x 64 KiB.
        if serde_json::to_vec(resolution).map_or(true, |bytes| bytes.len() > 65536) {
            return;
        }
        if self.entries.len() >= 32
            && !self.entries.contains_key(key)
            && let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (at, _))| *at)
                .map(|(key, _)| key.clone())
        {
            self.entries.remove(&oldest);
        }
        self.entries
            .insert(key.into(), (std::time::Instant::now(), resolution.clone()));
    }
}
