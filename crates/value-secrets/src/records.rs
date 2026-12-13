//! Ciphertext-only requests for the existing signed SQL provider. These are
//! native credential-service operations; no plaintext/DEK belongs in this API.
pub mod admin;
use crate::{Envelope, Error};
use fastgentic_provider_contracts::{
    Scope, identifier,
    value_secrets::{AdminGrant, AdminOperation, Metadata, RuntimeGrant, State},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Mutex,
    time::{Duration, Instant},
};
const STATEMENTS: [&str; 11] = [
    "values_create",
    "values_audit",
    "values_added",
    "values_changed",
    "values_add",
    "values_change",
    "values_rewrap",
    "values_get",
    "values_events",
    "values_revision",
    "values_list",
];
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct RecordMetadata {
    pub name: String,
    pub record_revision: u64,
    pub value_version: u64,
    pub state: State,
}
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct MetadataPage {
    pub scope: Scope,
    pub records: Vec<RecordMetadata>,
    pub after: Option<String>,
}
/// Trusted native-service policy; never read from a worker's operation request.
/// Only encrypted envelopes are cached. Identity, primary revision and Vault
/// authority are rechecked on every access, independently of these limits.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CachePolicy {
    pub schema_version: u32,
    pub capacity: usize,
    pub ttl_ms: u32,
    pub max_stale_ms: u32,
}
impl Default for CachePolicy {
    fn default() -> Self {
        Self {
            schema_version: 1,
            capacity: 32,
            ttl_ms: 1000,
            max_stale_ms: 0,
        }
    }
}
impl CachePolicy {
    fn validate(self) -> Result<Self, Error> {
        if self.schema_version != 1
            || self.capacity > 256
            || self.ttl_ms > 60_000
            || self.max_stale_ms != 0
        {
            return Err(Error::InvalidInput);
        }
        Ok(self)
    }
    fn enabled(self) -> bool {
        self.capacity > 0 && self.ttl_ms > 0
    }
    fn ttl(self) -> Duration {
        Duration::from_millis(u64::from(self.ttl_ms))
    }
}
/// A database/binding is installed for one exact full scope. SQL constraints
/// enforce that boundary as well as the caller's native authorization checks.
pub struct StoreBinding {
    scope: Scope,
    schema_version: u32,
    cache_policy: CachePolicy,
    encrypted_cache: Mutex<VecDeque<(Instant, u64, Envelope)>>,
}
impl StoreBinding {
    pub fn new(scope: Scope) -> Result<Self, Error> {
        Self::with_cache_policy(scope, CachePolicy::default())
    }
    pub fn with_cache_policy(scope: Scope, policy: CachePolicy) -> Result<Self, Error> {
        Self::with_schema_version(scope, policy, 1)
    }
    /// Trusted deployment selects schema 2 only after the explicit additive
    /// configuration migration; existing value rows and versions are retained.
    pub fn with_schema_version(
        scope: Scope,
        policy: CachePolicy,
        schema_version: u32,
    ) -> Result<Self, Error> {
        if !matches!(schema_version, 1 | 2) {
            return Err(Error::InvalidInput);
        }
        let policy = policy.validate()?;
        scope.validate().map_err(|_| Error::InvalidInput)?;
        Ok(Self {
            scope,
            schema_version,
            cache_policy: policy,
            encrypted_cache: Mutex::new(VecDeque::new()),
        })
    }
    fn current(&self, query: Value) -> Value {
        json!({"schema_version":self.schema_version,"statements":[query]})
    }
    pub fn sqlite_statements(&self) -> BTreeMap<String, String> {
        let s = &self.scope;
        let constraint = format!(
            "project='{}' AND environment='{}' AND application='{}' AND tenant='{}'",
            s.project, s.environment, s.application, s.tenant
        );
        let create = format!(
            "CREATE TABLE scoped_values(project TEXT NOT NULL,environment TEXT NOT NULL,application TEXT NOT NULL,tenant TEXT NOT NULL,name TEXT PRIMARY KEY,record_revision INTEGER NOT NULL CHECK(record_revision>0),value_version INTEGER NOT NULL CHECK(value_version>0),state TEXT NOT NULL CHECK(state IN ('present','removed')),envelope TEXT,actor TEXT NOT NULL,operation TEXT NOT NULL CHECK(operation IN ('add','update','remove','rewrap')),CHECK({constraint}),CHECK((state='present' AND envelope IS NOT NULL) OR (state='removed' AND envelope IS NULL)))"
        );
        let audit = "CREATE TABLE scoped_value_events(sequence INTEGER PRIMARY KEY AUTOINCREMENT,name TEXT NOT NULL,record_revision INTEGER NOT NULL,value_version INTEGER NOT NULL,state TEXT NOT NULL,actor TEXT NOT NULL,operation TEXT NOT NULL)";
        let trigger = |event: &str| {
            format!(
                "CREATE TRIGGER scoped_values_{event} AFTER {event} ON scoped_values BEGIN INSERT INTO scoped_value_events(name,record_revision,value_version,state,actor,operation) VALUES(NEW.name,NEW.record_revision,NEW.value_version,NEW.state,NEW.actor,NEW.operation); END"
            )
        };
        [
            ("values_create",create),("values_audit",audit.into()),("values_added",trigger("INSERT")),("values_changed",trigger("UPDATE")),
            ("values_add",format!("INSERT INTO scoped_values(project,environment,application,tenant,name,record_revision,value_version,state,envelope,actor,operation) VALUES('{}','{}','{}','{}',?1,1,1,'present',?2,?3,'add') ON CONFLICT(name) DO NOTHING RETURNING record_revision,value_version,state",s.project,s.environment,s.application,s.tenant)),
            ("values_change","UPDATE scoped_values SET record_revision=?2,value_version=?3,state=?4,envelope=?5,actor=?6,operation=?7 WHERE name=?1 AND record_revision=?8 AND value_version=?9 AND ?2=?8+1 AND ((?7='update' AND ?4='present' AND ?3=?9+1) OR (?7='remove' AND state='present' AND ?4='removed' AND ?3=?9+1)) RETURNING record_revision,value_version,state".into()),
            ("values_rewrap","UPDATE scoped_values SET record_revision=?2,envelope=?3,actor=?4,operation='rewrap' WHERE name=?1 AND record_revision=?5 AND value_version=?6 AND state='present' AND ?2=?5+1 AND json_extract(envelope,'$.ciphertext_base64')=json_extract(?3,'$.ciphertext_base64') AND json_extract(envelope,'$.nonce_hex')=json_extract(?3,'$.nonce_hex') AND json_extract(envelope,'$.algorithm')=json_extract(?3,'$.algorithm') AND json_extract(envelope,'$.metadata')=json_extract(?3,'$.metadata') RETURNING record_revision,value_version,state".into()),
            ("values_get","SELECT record_revision,value_version,state,COALESCE(envelope,'') AS envelope FROM scoped_values WHERE name=?1".into()),
            ("values_revision","SELECT record_revision,value_version,state FROM scoped_values WHERE name=?1".into()),
            ("values_list",format!("SELECT name,record_revision,value_version,state FROM scoped_values WHERE ({constraint}) AND name IN (SELECT value FROM json_each(?1)) AND name>?2 ORDER BY name LIMIT 33")),
            ("values_events","SELECT sequence,record_revision,value_version,state,operation FROM scoped_value_events WHERE name=?1 AND sequence>?2 ORDER BY sequence LIMIT 64".into()),
        ].into_iter().map(|(name,sql)|(name.into(),sql)).collect()
    }
    /// Same versioned operations on the existing PostgreSQL SQL capability.
    /// The operator supplies these statements in its trusted private binding.
    pub fn postgres_statements(&self) -> Value {
        let mut scripts = self.sqlite_statements();
        scripts.insert(
            "values_create".into(),
            scripts["values_create"]
                .replace("record_revision INTEGER", "record_revision BIGINT")
                .replace("value_version INTEGER", "value_version BIGINT"),
        );
        scripts.insert("values_audit".into(),"CREATE TABLE scoped_value_events(sequence BIGSERIAL PRIMARY KEY,name TEXT NOT NULL,record_revision BIGINT NOT NULL,value_version BIGINT NOT NULL,state TEXT NOT NULL,actor TEXT NOT NULL,operation TEXT NOT NULL)".into());
        scripts.insert("values_added".into(),"CREATE FUNCTION scoped_values_audit() RETURNS trigger LANGUAGE plpgsql AS $fg_values$ BEGIN INSERT INTO scoped_value_events(name,record_revision,value_version,state,actor,operation) VALUES(NEW.name,NEW.record_revision,NEW.value_version,NEW.state,NEW.actor,NEW.operation); RETURN NEW; END; $fg_values$".into());
        scripts.insert("values_changed".into(),"CREATE TRIGGER scoped_values_changed AFTER INSERT OR UPDATE ON scoped_values FOR EACH ROW EXECUTE FUNCTION scoped_values_audit()".into());
        let mut result = serde_json::Map::new();
        for (name, mut sql) in scripts {
            for index in (1..=9).rev() {
                sql = sql.replace(&format!("?{index}"), &format!("${index}"));
            }
            if name == "values_list" {
                sql = sql.replace(
                    "json_each($1)",
                    "jsonb_array_elements_text($1::jsonb) AS allowed(value)",
                );
            }
            for field in ["ciphertext_base64", "nonce_hex", "algorithm", "metadata"] {
                let operator = if field == "metadata" { "->" } else { "->>" };
                for source in ["envelope", "$3"] {
                    sql = sql.replace(
                        &format!("json_extract({source},'$.{field}')"),
                        &format!("({source}::jsonb{operator}'{field}')"),
                    );
                }
            }
            let columns: Vec<(&str, &str)> = match name.as_str() {
                "values_add" | "values_change" | "values_rewrap" | "values_revision" => vec![
                    ("record_revision", "integer"),
                    ("value_version", "integer"),
                    ("state", "text"),
                ],
                "values_get" => vec![
                    ("record_revision", "integer"),
                    ("value_version", "integer"),
                    ("state", "text"),
                    ("envelope", "text"),
                ],
                "values_events" => vec![
                    ("sequence", "integer"),
                    ("record_revision", "integer"),
                    ("value_version", "integer"),
                    ("state", "text"),
                    ("operation", "text"),
                ],
                "values_list" => vec![
                    ("name", "text"),
                    ("record_revision", "integer"),
                    ("value_version", "integer"),
                    ("state", "text"),
                ],
                _ => vec![],
            };
            let read_only = matches!(
                name.as_str(),
                "values_get" | "values_events" | "values_revision" | "values_list"
            );
            result.insert(
                name,
                json!({"sql":sql,"read_only":read_only,"columns":columns}),
            );
        }
        Value::Object(result)
    }
    pub fn statement_names() -> &'static [&'static str] {
        &STATEMENTS
    }
    pub fn migration() -> Value {
        json!({"schema_version":0,"migrate_to":1,"statements":STATEMENTS[..4].iter().map(|name|query(name,vec![],false,&[])).collect::<Vec<_>>()})
    }
    fn metadata(&self, metadata: &Metadata) -> Result<(), Error> {
        metadata.validate().map_err(|_| Error::InvalidInput)?;
        if metadata.scope != self.scope {
            return Err(Error::Denied);
        }
        if metadata.version > i64::MAX as u64 {
            return Err(Error::Exhausted);
        }
        Ok(())
    }
    fn envelope(&self, envelope: &Envelope) -> Result<String, Error> {
        self.metadata(&envelope.metadata)?;
        if envelope.schema_version != 1
            || envelope.metadata.state != State::Present
            || envelope.algorithm != "aes256-gcm96"
            || envelope.nonce_hex.len() != 24
            || envelope.ciphertext_base64.len() > 5500
            || envelope.wrapped_key.ciphertext.len() > 4096
        {
            return Err(Error::InvalidInput);
        }
        let bytes = serde_json::to_string(envelope).map_err(|_| Error::InvalidInput)?;
        if bytes.len() > 8192 {
            return Err(Error::Exhausted);
        }
        Ok(bytes)
    }
    pub fn add(
        &self,
        grant: &AdminGrant,
        actor: &str,
        envelope: &Envelope,
    ) -> Result<Value, Error> {
        grant
            .authorize(
                actor,
                &self.scope,
                &envelope.metadata.name,
                AdminOperation::Add,
            )
            .map_err(|_| Error::Denied)?;
        identifier(actor).map_err(|_| Error::InvalidInput)?;
        if envelope.metadata.version != 1 {
            return Err(Error::InvalidInput);
        }
        let value = self.envelope(envelope)?;
        Ok(self.current(query(
            "values_add",
            vec![json!(envelope.metadata.name), json!(value), json!(actor)],
            false,
            &[
                ("record_revision", "integer"),
                ("value_version", "integer"),
                ("state", "text"),
            ],
        )))
    }
    pub fn change(
        &self,
        grant: &AdminGrant,
        actor: &str,
        expected_revision: u64,
        expected_value_version: u64,
        metadata: &Metadata,
        envelope: Option<&Envelope>,
    ) -> Result<Value, Error> {
        let operation = if metadata.state == State::Removed {
            AdminOperation::Remove
        } else {
            AdminOperation::Update
        };
        grant
            .authorize(actor, &self.scope, &metadata.name, operation)
            .map_err(|_| Error::Denied)?;
        self.metadata(metadata)?;
        identifier(actor).map_err(|_| Error::InvalidInput)?;
        if metadata.version
            != expected_value_version
                .checked_add(1)
                .ok_or(Error::Exhausted)?
        {
            return Err(Error::InvalidInput);
        }
        let value = match (metadata.state, envelope) {
            (State::Present, Some(envelope)) if envelope.metadata == *metadata => {
                json!(self.envelope(envelope)?)
            }
            (State::Removed, None) => Value::Null,
            _ => return Err(Error::InvalidInput),
        };
        self.change_query(
            actor,
            expected_revision,
            expected_value_version,
            metadata,
            value,
            if metadata.state == State::Removed {
                "remove"
            } else {
                "update"
            },
        )
    }
    /// Separate SQL capability: rewrap cannot alter ciphertext, nonce, metadata
    /// or value version, even if a caller bypasses this native request builder.
    pub fn rewrap(
        &self,
        grant: &crate::Grant,
        actor: &str,
        expected_revision: u64,
        envelope: &Envelope,
    ) -> Result<Value, Error> {
        grant.authorize(actor, &envelope.metadata, crate::Operation::Rewrap)?;
        self.metadata(&envelope.metadata)?;
        identifier(actor).map_err(|_| Error::InvalidInput)?;
        if expected_revision == 0 || expected_revision >= i64::MAX as u64 {
            return Err(Error::Exhausted);
        }
        let value = self.envelope(envelope)?;
        Ok(self.current(query(
            "values_rewrap",
            vec![
                json!(envelope.metadata.name),
                json!(expected_revision + 1),
                json!(value),
                json!(actor),
                json!(expected_revision),
                json!(envelope.metadata.version),
            ],
            false,
            &[
                ("record_revision", "integer"),
                ("value_version", "integer"),
                ("state", "text"),
            ],
        )))
    }
    fn change_query(
        &self,
        actor: &str,
        expected_revision: u64,
        expected_value_version: u64,
        metadata: &Metadata,
        value: Value,
        operation: &str,
    ) -> Result<Value, Error> {
        if expected_revision == 0
            || expected_revision >= i64::MAX as u64
            || expected_value_version == 0
            || expected_value_version > i64::MAX as u64
        {
            return Err(Error::Exhausted);
        }
        Ok(self.current(query(
            "values_change",
            vec![
                json!(metadata.name),
                json!(expected_revision + 1),
                json!(metadata.version),
                json!(if metadata.state == State::Removed {
                    "removed"
                } else {
                    "present"
                }),
                value,
                json!(actor),
                json!(operation),
                json!(expected_revision),
                json!(expected_value_version),
            ],
            false,
            &[
                ("record_revision", "integer"),
                ("value_version", "integer"),
                ("state", "text"),
            ],
        )))
    }
    pub fn get(&self, grant: &RuntimeGrant, actor: &str, name: &str) -> Result<Value, Error> {
        grant
            .authorize(actor, &self.scope, name)
            .map_err(|_| Error::Denied)?;
        Ok(self.current(query(
            "values_get",
            vec![json!(name)],
            true,
            &[
                ("record_revision", "integer"),
                ("value_version", "integer"),
                ("state", "text"),
                ("envelope", "text"),
            ],
        )))
    }
    fn authorize_list(&self, grant: &AdminGrant, actor: &str, after: &str) -> Result<(), Error> {
        if grant.names.is_empty() || grant.names.len() > 64 {
            return Err(Error::InvalidInput);
        }
        if !after.is_empty() {
            identifier(after).map_err(|_| Error::InvalidInput)?;
        }
        for name in &grant.names {
            grant
                .authorize(actor, &self.scope, name, AdminOperation::List)
                .map_err(|_| Error::Denied)?;
        }
        if grant.names.iter().map(|name| name.len() + 3).sum::<usize>() + 1 > 8192 {
            return Err(Error::Exhausted);
        }
        Ok(())
    }
    /// Enumerate only explicitly granted names, without ciphertext or values.
    /// The caller must freshly authenticate the operator for this invocation.
    pub fn list(&self, grant: &AdminGrant, actor: &str, after: &str) -> Result<Value, Error> {
        self.authorize_list(grant, actor, after)?;
        let names = serde_json::to_string(&grant.names).map_err(|_| Error::InvalidInput)?;
        Ok(self.current(query(
            "values_list",
            vec![json!(names), json!(after)],
            true,
            &[
                ("name", "text"),
                ("record_revision", "integer"),
                ("value_version", "integer"),
                ("state", "text"),
            ],
        )))
    }
    pub fn listed(
        &self,
        grant: &AdminGrant,
        actor: &str,
        after: &str,
        reply: &Value,
    ) -> Result<MetadataPage, Error> {
        self.authorize_list(grant, actor, after)?;
        let results = reply["results"]
            .as_array()
            .filter(|rows| rows.len() == 1)
            .ok_or(Error::Integrity)?;
        let rows = results[0]["rows"]
            .as_array()
            .filter(|rows| rows.len() <= 33)
            .ok_or(Error::Integrity)?;
        let mut records: Vec<RecordMetadata> = Vec::new();
        for row in rows {
            let row = row
                .as_array()
                .filter(|row| row.len() == 4)
                .ok_or(Error::Integrity)?;
            let name = row[0].as_str().ok_or(Error::Integrity)?;
            if !grant.names.contains(name)
                || identifier(name).is_err()
                || name <= after
                || records
                    .last()
                    .is_some_and(|previous| previous.name.as_str() >= name)
            {
                return Err(Error::Integrity);
            }
            let revision = row[1]
                .as_u64()
                .filter(|value| *value > 0 && *value <= i64::MAX as u64)
                .ok_or(Error::Integrity)?;
            let version = row[2]
                .as_u64()
                .filter(|value| *value > 0 && *value <= revision)
                .ok_or(Error::Integrity)?;
            let state = match row[3].as_str() {
                Some("present") => State::Present,
                Some("removed") => State::Removed,
                _ => return Err(Error::Integrity),
            };
            records.push(RecordMetadata {
                name: name.into(),
                record_revision: revision,
                value_version: version,
                state,
            });
        }
        let more = records.len() > 32;
        records.truncate(32);
        let after = if more {
            records.last().map(|record| record.name.clone())
        } else {
            None
        };
        Ok(MetadataPage {
            scope: self.scope.clone(),
            records,
            after,
        })
    }
    /// Fresh signed identity is required even for metadata-only administration.
    pub async fn list_with_identity<F, Sql, A, Auth>(
        &self,
        grant: &AdminGrant,
        actor: &str,
        after: &str,
        sql: F,
        authenticate: A,
    ) -> Result<MetadataPage, Error>
    where
        F: FnOnce(Value) -> Sql,
        Sql: Future<Output = Result<Value, Error>>,
        A: FnOnce(Value) -> Auth,
        Auth: Future<Output = Result<Value, Error>>,
    {
        let request = self.list(grant, actor, after)?;
        let expected = grant
            .names
            .iter()
            .map(|name| crate::identity::admin_permission(&self.scope, name, AdminOperation::List))
            .collect::<Result<Vec<_>, _>>()?;
        let projection = authenticate(json!({"op":"authorize","scopes":expected})).await?;
        let lease =
            crate::identity::Lease::checked_permissions(actor, &self.scope, &expected, projection)?;
        lease.check()?;
        let reply = sql(request).await?;
        lease.check()?;
        self.listed(grant, actor, after, &reply)
    }
    /// Decode only the bounded reply from the trusted signed `values_get`
    /// dispatch. Reauthorize independently of request creation or cache use.
    /// Missing rows and tombstones never fall back to another scope or version.
    pub fn runtime_envelope(
        &self,
        grant: &RuntimeGrant,
        actor: &str,
        name: &str,
        reply: &Value,
    ) -> Result<Option<Envelope>, Error> {
        grant
            .authorize(actor, &self.scope, name)
            .map_err(|_| Error::Denied)?;
        let results = reply
            .get("results")
            .and_then(Value::as_array)
            .filter(|rows| rows.len() == 1)
            .ok_or(Error::Integrity)?;
        let rows = results[0]
            .get("rows")
            .and_then(Value::as_array)
            .filter(|rows| rows.len() <= 1)
            .ok_or(Error::Integrity)?;
        let Some(row) = rows.first() else {
            return Ok(None);
        };
        let row = row
            .as_array()
            .filter(|row| row.len() == 4)
            .ok_or(Error::Integrity)?;
        let revision = row[0]
            .as_u64()
            .filter(|revision| *revision > 0 && *revision <= i64::MAX as u64)
            .ok_or(Error::Integrity)?;
        let version = row[1]
            .as_u64()
            .filter(|version| *version > 0 && *version <= revision)
            .ok_or(Error::Integrity)?;
        let encoded = row[3]
            .as_str()
            .filter(|text| text.len() <= 8192)
            .ok_or(Error::Integrity)?;
        if row[2] == "removed" {
            return if encoded.is_empty() {
                Ok(None)
            } else {
                Err(Error::Integrity)
            };
        }
        if row[2] != "present" {
            return Err(Error::Integrity);
        }
        let envelope: Envelope = serde_json::from_str(encoded).map_err(|_| Error::Integrity)?;
        let expected = Metadata {
            schema_version: 1,
            scope: self.scope.clone(),
            name: name.into(),
            version,
            state: State::Present,
        };
        if envelope.metadata != expected || self.envelope(&envelope).is_err() {
            return Err(Error::Integrity);
        }
        Ok(Some(envelope))
    }
    /// Native credential resolution through an existing signed SQL dispatch.
    /// Recheck an existing signed identity lease on every access, including hits.
    /// The identity callback must invoke the trusted existing identity route;
    /// its input/reply contain public grant metadata, never tokens or values.
    pub async fn resolve_with_identity<F, Fut, T, A, Auth>(
        &self,
        actor: &str,
        name: &str,
        authority: (&RuntimeGrant, &crate::Grant),
        key: (&crate::VaultTransit, T),
        dispatch: F,
        authenticate: A,
    ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, Error>
    where
        F: FnMut(Value) -> Fut,
        Fut: std::future::Future<Output = Result<Value, Error>>,
        T: FnOnce() -> Result<zeroize::Zeroizing<String>, Error>,
        A: FnOnce(Value) -> Auth,
        Auth: std::future::Future<Output = Result<Value, Error>>,
    {
        self.resolve_with_identity_async_token(
            actor,
            name,
            authority,
            (key.0, || std::future::ready(key.1())),
            dispatch,
            authenticate,
        )
        .await
    }
    /// Fresh workload assertion delivery and Vault login are part of the same
    /// signed-identity/primary-revision read. No runtime Vault token is stored.
    /// Rejected identity, missing records and denied grants never request an
    /// assertion. The caller bounds the whole future with its operation deadline.
    pub async fn resolve_with_workload_identity<F, Fut, J, Assertion, A, Auth>(
        &self,
        actor: &str,
        name: &str,
        authority: (&RuntimeGrant, &crate::Grant),
        key: (&crate::VaultTransit, &crate::workload::JwtLogin, J),
        dispatch: F,
        authenticate: A,
    ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, Error>
    where
        F: FnMut(Value) -> Fut,
        Fut: std::future::Future<Output = Result<Value, Error>>,
        J: FnOnce() -> Assertion,
        Assertion: std::future::Future<Output = Result<zeroize::Zeroizing<String>, Error>>,
        A: FnOnce(Value) -> Auth,
        Auth: std::future::Future<Output = Result<Value, Error>>,
    {
        let (provider, login, assertion) = key;
        self.resolve_with_identity_async_token(
            actor,
            name,
            authority,
            (provider, || async {
                provider
                    .authenticate_jwt(login, assertion().await?)
                    .await?
                    .token()
            }),
            dispatch,
            authenticate,
        )
        .await
    }
    async fn resolve_with_identity_async_token<F, Fut, T, Token, A, Auth>(
        &self,
        actor: &str,
        name: &str,
        authority: (&RuntimeGrant, &crate::Grant),
        key: (&crate::VaultTransit, T),
        dispatch: F,
        authenticate: A,
    ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, Error>
    where
        F: FnMut(Value) -> Fut,
        Fut: std::future::Future<Output = Result<Value, Error>>,
        T: FnOnce() -> Token,
        Token: std::future::Future<Output = Result<zeroize::Zeroizing<String>, Error>>,
        A: FnOnce(Value) -> Auth,
        Auth: std::future::Future<Output = Result<Value, Error>>,
    {
        let (runtime, decryption) = authority;
        runtime
            .authorize(actor, &self.scope, name)
            .map_err(|_| Error::Denied)?;
        decryption.authorize(
            actor,
            &Metadata {
                schema_version: 1,
                scope: self.scope.clone(),
                name: name.into(),
                version: 1,
                state: State::Present,
            },
            crate::Operation::Decrypt,
        )?;
        let permission = crate::identity::permission(&self.scope, name)?;
        let reply = authenticate(json!({"op":"authorize","scopes":[permission]})).await?;
        let lease = crate::identity::Lease::checked(actor, &self.scope, name, reply)?;
        lease.check()?;
        let (provider, token) = key;
        let value = self
            .resolve_async_token(actor, name, authority, provider, dispatch, || async {
                lease.check()?;
                let token = token().await?;
                lease.check()?;
                Ok(token)
            })
            .await?;
        lease.check()?;
        Ok(value)
    }
    /// Native credential resolution through an existing signed SQL dispatch.
    /// The deployment supplies current trusted identity/grants on every call;
    /// worker input must never construct these authorities. No plaintext or DEK
    /// is retained here or passed to SQL. Expiry/refresh belongs to that trusted
    /// identity delivery, which must fail closed before calling this operation.
    pub async fn resolve<F, Fut, T>(
        &self,
        actor: &str,
        name: &str,
        authority: (&RuntimeGrant, &crate::Grant),
        provider: &crate::VaultTransit,
        dispatch: F,
        token: T,
    ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, Error>
    where
        F: FnMut(Value) -> Fut,
        Fut: std::future::Future<Output = Result<Value, Error>>,
        T: FnOnce() -> Result<zeroize::Zeroizing<String>, Error>,
    {
        self.resolve_async_token(actor, name, authority, provider, dispatch, || {
            std::future::ready(token())
        })
        .await
    }
    async fn resolve_async_token<F, Fut, T, Token>(
        &self,
        actor: &str,
        name: &str,
        authority: (&RuntimeGrant, &crate::Grant),
        provider: &crate::VaultTransit,
        mut dispatch: F,
        token: T,
    ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, Error>
    where
        F: FnMut(Value) -> Fut,
        Fut: std::future::Future<Output = Result<Value, Error>>,
        T: FnOnce() -> Token,
        Token: std::future::Future<Output = Result<zeroize::Zeroizing<String>, Error>>,
    {
        let (runtime, decryption) = authority;
        let request = self.get(runtime, actor, name)?;
        decryption.authorize(
            actor,
            &Metadata {
                schema_version: 1,
                scope: self.scope.clone(),
                name: name.into(),
                version: 1,
                state: State::Present,
            },
            crate::Operation::Decrypt,
        )?;
        // Every access checks the authoritative primary revision, even a cache
        // hit or a missed/reordered notification. No offline stale policy.
        let revision = self.current(query(
            "values_revision",
            vec![json!(name)],
            true,
            &[
                ("record_revision", "integer"),
                ("value_version", "integer"),
                ("state", "text"),
            ],
        ));
        let reply = match dispatch(revision).await {
            Ok(reply) => reply,
            Err(error) => {
                let _ = self.forget(name);
                return Err(error);
            }
        };
        let observed = match revision_row(&reply) {
            Ok(observed) => observed,
            Err(error) => {
                let _ = self.forget(name);
                return Err(error);
            }
        };
        let Some((revision, version, State::Present)) = observed else {
            self.forget(name)?;
            return Ok(None);
        };
        let cached = {
            let mut cache = self
                .encrypted_cache
                .lock()
                .map_err(|_| Error::Unavailable)?;
            cache.retain(|(time, _, _)| {
                self.cache_policy.enabled() && time.elapsed() < self.cache_policy.ttl()
            });
            cache
                .iter()
                .find(|(_, r, envelope)| {
                    *r == revision
                        && envelope.metadata.name == name
                        && envelope.metadata.version == version
                })
                .map(|(_, _, envelope)| envelope.clone())
        };
        let envelope = if let Some(envelope) = cached {
            envelope
        } else {
            self.forget(name)?;
            let reply = dispatch(request).await?;
            let Some(envelope) = self.runtime_envelope(runtime, actor, name, &reply)? else {
                return Ok(None);
            };
            let fresh_revision = reply["results"][0]["rows"][0][0]
                .as_u64()
                .ok_or(Error::Integrity)?;
            if fresh_revision < revision
                || envelope.metadata.version < version
                || (fresh_revision == revision && envelope.metadata.version != version)
            {
                return Err(Error::Integrity);
            }
            let mut cache = self
                .encrypted_cache
                .lock()
                .map_err(|_| Error::Unavailable)?;
            cache.retain(|(time, _, old)| {
                self.cache_policy.enabled()
                    && time.elapsed() < self.cache_policy.ttl()
                    && old.metadata.name != name
            });
            while self.cache_policy.enabled() && cache.len() >= self.cache_policy.capacity {
                cache.pop_front();
            }
            if self.cache_policy.enabled() {
                cache.push_back((Instant::now(), fresh_revision, envelope.clone()));
            }
            envelope
        };
        provider.check(&envelope.metadata, &envelope)?;
        let token = token().await?;
        provider
            .open(decryption, actor, &envelope.metadata, &envelope, || {
                Ok(token)
            })
            .await
            .map(Some)
    }
    fn forget(&self, name: &str) -> Result<(), Error> {
        self.encrypted_cache
            .lock()
            .map_err(|_| Error::Unavailable)?
            .retain(|(_, _, envelope)| envelope.metadata.name != name);
        Ok(())
    }
    /// A trusted event may evict early; old, duplicate or reordered events can
    /// only cause a cache miss. Primary revision checks cover dropped events.
    pub fn invalidate(&self, grant: &RuntimeGrant, actor: &str, name: &str) -> Result<(), Error> {
        grant
            .authorize(actor, &self.scope, name)
            .map_err(|_| Error::Denied)?;
        self.forget(name)
    }
    pub fn events(
        &self,
        grant: &RuntimeGrant,
        actor: &str,
        name: &str,
        after: u64,
    ) -> Result<Value, Error> {
        grant
            .authorize(actor, &self.scope, name)
            .map_err(|_| Error::Denied)?;
        if after > i64::MAX as u64 {
            return Err(Error::Exhausted);
        }
        Ok(self.current(query(
            "values_events",
            vec![json!(name), json!(after)],
            true,
            &[
                ("sequence", "integer"),
                ("record_revision", "integer"),
                ("value_version", "integer"),
                ("state", "text"),
                ("operation", "text"),
            ],
        )))
    }
}
fn revision_row(reply: &Value) -> Result<Option<(u64, u64, State)>, Error> {
    let results = reply
        .get("results")
        .and_then(Value::as_array)
        .filter(|rows| rows.len() == 1)
        .ok_or(Error::Integrity)?;
    let rows = results[0]
        .get("rows")
        .and_then(Value::as_array)
        .filter(|rows| rows.len() <= 1)
        .ok_or(Error::Integrity)?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let row = row
        .as_array()
        .filter(|row| row.len() == 3)
        .ok_or(Error::Integrity)?;
    let revision = row[0]
        .as_u64()
        .filter(|r| *r > 0 && *r <= i64::MAX as u64)
        .ok_or(Error::Integrity)?;
    let version = row[1]
        .as_u64()
        .filter(|v| *v > 0 && *v <= revision)
        .ok_or(Error::Integrity)?;
    let state = match row[2].as_str() {
        Some("present") => State::Present,
        Some("removed") => State::Removed,
        _ => return Err(Error::Integrity),
    };
    Ok(Some((revision, version, state)))
}
fn query(
    statement: &str,
    parameters: Vec<Value>,
    read_only: bool,
    columns: &[(&str, &str)],
) -> Value {
    json!({"statement":statement,"parameters":parameters,"read_only":read_only,"columns":columns})
}

#[cfg(test)]
mod runtime_reply_tests {
    use super::*;
    #[tokio::test]
    async fn workload_delivery_follows_identity_and_primary_state_without_fallback() {
        let (binding, runtime, _) = fixture();
        let decryption = crate::Grant {
            actor: runtime.actor.clone(),
            scope: runtime.scope.clone(),
            names: runtime.handles.clone(),
            operations: [crate::Operation::Decrypt].into(),
        };
        let provider =
            crate::VaultTransit::new("https://vault.invalid/", "envelope", 1, None, false).unwrap();
        let login = crate::workload::JwtLogin::new("workload", "runtime", 2).unwrap();
        for scenario in 0..5 {
            let result = binding.resolve_with_workload_identity(
                if scenario == 0 { "foreign" } else { "runtime" },
                "model-key",
                (&runtime, &decryption),
                (&provider, &login, || async { panic!("rejected or absent read requested assertion") }),
                |_| async {
                    assert!(scenario >= 2, "unauthorized identity reached SQL");
                    match scenario {
                        2 => Ok(json!({"results":[{"rows":[]}]})),
                        3 => Ok(json!({"results":[{"rows":[[2,2,"removed"]]}]})),
                        _ => Err(Error::Unavailable),
                    }
                },
                |_| async {
                    assert_ne!(scenario, 0, "denied actor reached identity");
                    if scenario == 1 { return Err(Error::Denied); }
                    let expires = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64 + 30_000;
                    Ok(json!({"contract_version":1,"actor":"runtime","tenant":runtime.scope.tenant,
                        "scopes":[crate::identity::permission(&runtime.scope,"model-key").unwrap()],
                        "expires_unix_ms":expires}))
                },
            ).await;
            match scenario {
                0 | 1 => assert!(matches!(result, Err(Error::Denied))),
                2 | 3 => assert!(matches!(result, Ok(None))),
                _ => assert!(matches!(result, Err(Error::Unavailable))),
            }
        }
    }
    #[test]
    fn additive_configuration_schema_requires_explicit_binding_version() {
        let (binding, runtime, envelope) = fixture();
        let upgraded =
            StoreBinding::with_schema_version(runtime.scope.clone(), CachePolicy::default(), 2)
                .unwrap();
        assert_eq!(
            binding
                .get(&runtime, "runtime", &envelope.metadata.name)
                .unwrap()["schema_version"],
            1
        );
        assert_eq!(
            upgraded
                .get(&runtime, "runtime", &envelope.metadata.name)
                .unwrap()["schema_version"],
            2
        );
        for version in [0, 3, u32::MAX] {
            assert!(matches!(
                StoreBinding::with_schema_version(
                    runtime.scope.clone(),
                    CachePolicy::default(),
                    version
                ),
                Err(Error::InvalidInput)
            ));
        }
    }
    #[test]
    fn operator_cache_policy_rejects_unbounded_or_offline_authority() {
        let (binding, _, _) = fixture();
        for value in [
            json!({"schema_version":2,"capacity":32,"ttl_ms":1000,"max_stale_ms":0}),
            json!({"schema_version":1,"capacity":257,"ttl_ms":1000,"max_stale_ms":0}),
            json!({"schema_version":1,"capacity":32,"ttl_ms":60001,"max_stale_ms":0}),
            json!({"schema_version":1,"capacity":32,"ttl_ms":1000,"max_stale_ms":1}),
        ] {
            let policy: CachePolicy = serde_json::from_value(value).unwrap();
            assert!(matches!(
                StoreBinding::with_cache_policy(binding.scope.clone(), policy),
                Err(Error::InvalidInput)
            ));
        }
        assert!(serde_json::from_value::<CachePolicy>(json!({"schema_version":1,"capacity":32,"ttl_ms":1000,"max_stale_ms":0,"offline":true})).is_err());
    }
    #[tokio::test]
    async fn ciphertext_cache_is_bounded_expires_and_still_checks_primary_on_hits() {
        for (capacity, ttl_ms) in [(32, 1000), (2, 250), (0, 1000), (32, 0), (256, 60_000)] {
            let (_, mut runtime, mut envelope) = fixture();
            let binding = StoreBinding::with_cache_policy(
                runtime.scope.clone(),
                CachePolicy {
                    capacity,
                    ttl_ms,
                    ..CachePolicy::default()
                },
            )
            .unwrap();
            let expected = if ttl_ms == 0 { 0 } else { capacity.min(40) };
            runtime.handles = (0..40).map(|index| format!("key-{index}")).collect();
            let decryption = crate::Grant {
                actor: runtime.actor.clone(),
                scope: runtime.scope.clone(),
                names: runtime.handles.clone(),
                operations: [crate::Operation::Decrypt].into(),
            };
            // Deliberately mismatched key: exercise cache policy without a network
            // service or pretending this parser fixture is decryptable ciphertext.
            let provider =
                crate::VaultTransit::new("https://vault.invalid/", "wrong-key", 1, None, false)
                    .unwrap();
            for index in 0..40 {
                let name = format!("key-{index}");
                envelope.metadata.name = name.clone();
                let encoded = serde_json::to_string(&envelope).unwrap();
                assert!(matches!(
                    binding
                        .resolve(
                            "runtime",
                            &name,
                            (&runtime, &decryption),
                            &provider,
                            |request| std::future::ready(Ok(
                                if request["statements"][0]["statement"] == "values_revision" {
                                    json!({"results":[{"rows":[[1,1,"present"]]}]})
                                } else {
                                    json!({"results":[{"rows":[[1,1,"present",encoded]]}]})
                                }
                            )),
                            || panic!("mismatched key resolved a token")
                        )
                        .await,
                    Err(Error::Integrity)
                ));
            }
            assert_eq!(binding.encrypted_cache.lock().unwrap().len(), expected);
            assert!(
                capacity >= 40
                    || !binding
                        .encrypted_cache
                        .lock()
                        .unwrap()
                        .iter()
                        .any(|(_, _, e)| e.metadata.name == "key-0")
            );
            if binding.cache_policy.enabled() {
                assert!(matches!(
                    binding
                        .resolve(
                            "runtime",
                            "key-39",
                            (&runtime, &decryption),
                            &provider,
                            |request| {
                                assert_eq!(
                                    request["statements"][0]["statement"],
                                    "values_revision"
                                );
                                std::future::ready(Ok(
                                    json!({"results":[{"rows":[[1,1,"present"]]}]}),
                                ))
                            },
                            || panic!("cached ciphertext bypassed key validation")
                        )
                        .await,
                    Err(Error::Integrity)
                ));
            }
            for (time, _, _) in binding.encrypted_cache.lock().unwrap().iter_mut() {
                *time = Instant::now() - binding.cache_policy.ttl() - Duration::from_millis(1);
            }
            let fetched = std::cell::Cell::new(false);
            let encoded = serde_json::to_string(&envelope).unwrap();
            assert!(matches!(
                binding
                    .resolve(
                        "runtime",
                        "key-39",
                        (&runtime, &decryption),
                        &provider,
                        |request| std::future::ready(Ok(
                            if request["statements"][0]["statement"] == "values_revision" {
                                json!({"results":[{"rows":[[1,1,"present"]]}]})
                            } else {
                                fetched.set(true);
                                json!({"results":[{"rows":[[1,1,"present",encoded]]}]})
                            }
                        )),
                        || panic!("expired ciphertext bypassed key validation")
                    )
                    .await,
                Err(Error::Integrity)
            ));
            assert!(fetched.get());
            assert_eq!(
                binding.encrypted_cache.lock().unwrap().len(),
                usize::from(binding.cache_policy.enabled())
            );
        }
    }
    #[tokio::test]
    async fn resolver_denies_before_sql_and_never_falls_back_after_an_outage() {
        let scope = Scope {
            project: "fixture".into(),
            environment: "local".into(),
            application: "review".into(),
            tenant: "firm-a".into(),
        };
        let binding = StoreBinding::new(scope.clone()).unwrap();
        let runtime = RuntimeGrant {
            actor: "runtime".into(),
            scope: scope.clone(),
            handles: ["model-key".into()].into(),
        };
        let mut decryption = crate::Grant {
            actor: "runtime".into(),
            scope,
            names: ["model-key".into()].into(),
            operations: [crate::Operation::Encrypt].into(),
        };
        let provider =
            crate::VaultTransit::new("https://vault.invalid/", "envelope", 1, None, false).unwrap();
        let denied = binding
            .resolve(
                "runtime",
                "model-key",
                (&runtime, &decryption),
                &provider,
                |_| async { panic!("encryption-only role reached SQL") },
                || panic!("encryption-only role resolved a token"),
            )
            .await;
        assert!(matches!(denied, Err(Error::Denied)));
        decryption.operations = [crate::Operation::Decrypt].into();
        let unavailable = binding
            .resolve(
                "runtime",
                "model-key",
                (&runtime, &decryption),
                &provider,
                |_| async { Err(Error::Unavailable) },
                || panic!("SQL outage resolved a token"),
            )
            .await;
        assert!(matches!(unavailable, Err(Error::Unavailable)));
    }
    fn fixture() -> (StoreBinding, RuntimeGrant, Envelope) {
        let scope = Scope {
            project: "fixture".into(),
            environment: "local".into(),
            application: "review".into(),
            tenant: "firm-a".into(),
        };
        let binding = StoreBinding::new(scope.clone()).unwrap();
        let grant = RuntimeGrant {
            actor: "runtime".into(),
            scope: scope.clone(),
            handles: ["model-key".into()].into(),
        };
        // Parser-only fixture; no cryptographic validity is claimed here.
        let envelope = Envelope {
            schema_version: 1,
            metadata: Metadata {
                schema_version: 1,
                scope,
                name: "model-key".into(),
                version: 1,
                state: State::Present,
            },
            algorithm: "aes256-gcm96".into(),
            nonce_hex: "00".repeat(12),
            ciphertext_base64: "parser-fixture".into(),
            wrapped_key: crate::WrappedKey {
                key_id: "envelope".into(),
                key_version: 1,
                ciphertext: "vault:v1:parser-fixture".into(),
            },
        };
        (binding, grant, envelope)
    }
    #[test]
    fn malformed_rows_cannot_resurrect_or_rebind_a_secret() {
        let (binding, grant, envelope) = fixture();
        let encoded = serde_json::to_string(&envelope).unwrap();
        let valid = json!({"results":[{"rows":[[2,1,"present",encoded]]}]});
        assert!(
            binding
                .runtime_envelope(&grant, "runtime", &envelope.metadata.name, &valid)
                .unwrap()
                .is_some()
        );
        let mut replies = vec![
            json!({}),
            json!({"results":[]}),
            json!({"results":[{"rows":[[1,1,"present","{}"],[1,1,"present","{}"]]}]}),
        ];
        for row in [
            json!([0, 1, "present", encoded]),
            json!([-1, 1, "present", encoded]),
            json!([1, 2, "present", encoded]),
            json!([2, 0, "present", encoded]),
            json!([2, 2, "present", encoded]),
            json!([2, 1, "removed", encoded]),
            json!([2, 1, "unknown", encoded]),
            json!([2, 1, "present", null]),
            json!([2, 1, "present", encoded, "unexpected"]),
            json!([2, 1, "present", "x".repeat(8193)]),
        ] {
            replies.push(json!({"results":[{"rows":[row]}]}));
        }
        let mut foreign = envelope.clone();
        foreign.metadata.scope.tenant = "firm-b".into();
        replies.push(json!({"results":[{"rows":[[2,1,"present",serde_json::to_string(&foreign).unwrap()]]}]}));
        for reply in replies {
            assert!(matches!(
                binding.runtime_envelope(&grant, "runtime", &envelope.metadata.name, &reply),
                Err(Error::Integrity)
            ));
        }
        for reply in [
            json!({"results":[{"rows":[]}]}),
            json!({"results":[{"rows":[[3,2,"removed",""]]}]}),
        ] {
            assert!(
                binding
                    .runtime_envelope(&grant, "runtime", &envelope.metadata.name, &reply)
                    .unwrap()
                    .is_none()
            );
            assert!(matches!(
                binding.runtime_envelope(&grant, "revoked", "model-key", &reply),
                Err(Error::Denied)
            ));
        }
    }
    #[tokio::test]
    async fn cached_ciphertext_never_bypasses_primary_removal_outage_or_revision_checks() {
        let (binding, runtime, envelope) = fixture();
        let decryption = crate::Grant {
            actor: runtime.actor.clone(),
            scope: runtime.scope.clone(),
            names: runtime.handles.clone(),
            operations: [crate::Operation::Decrypt].into(),
        };
        let provider =
            crate::VaultTransit::new("https://vault.invalid/", "envelope", 1, None, false).unwrap();
        for reply in [
            json!({"results":[{"rows":[]}]}),
            json!({"results":[{"rows":[[3,2,"removed"]]}]}),
        ] {
            binding.encrypted_cache.lock().unwrap().push_back((
                Instant::now(),
                1,
                envelope.clone(),
            ));
            assert!(
                binding
                    .resolve(
                        "runtime",
                        "model-key",
                        (&runtime, &decryption),
                        &provider,
                        |_| std::future::ready(Ok(reply.clone())),
                        || panic!("primary removal reached Vault")
                    )
                    .await
                    .unwrap()
                    .is_none()
            );
            assert!(binding.encrypted_cache.lock().unwrap().is_empty());
        }
        binding
            .encrypted_cache
            .lock()
            .unwrap()
            .push_back((Instant::now(), 1, envelope.clone()));
        assert!(matches!(
            binding
                .resolve(
                    "runtime",
                    "model-key",
                    (&runtime, &decryption),
                    &provider,
                    |_| std::future::ready(Err(Error::Unavailable)),
                    || panic!("primary outage reached Vault")
                )
                .await,
            Err(Error::Unavailable)
        ));
        assert!(binding.encrypted_cache.lock().unwrap().is_empty());
        // A later row may advance, but must never regress the observed primary
        // revision or change a value version under an identical revision.
        let mut next = envelope.clone();
        next.metadata.version = 2;
        for (observed, fresh) in [
            (
                json!([4, 2, "present"]),
                json!([3, 1, "present", serde_json::to_string(&envelope).unwrap()]),
            ),
            (
                json!([2, 1, "present"]),
                json!([2, 2, "present", serde_json::to_string(&next).unwrap()]),
            ),
        ] {
            let mut replies = VecDeque::from([
                json!({"results":[{"rows":[observed]}]}),
                json!({"results":[{"rows":[fresh]}]}),
            ]);
            assert!(matches!(
                binding
                    .resolve(
                        "runtime",
                        "model-key",
                        (&runtime, &decryption),
                        &provider,
                        |_| std::future::ready(Ok(replies.pop_front().unwrap())),
                        || panic!("inconsistent row reached Vault")
                    )
                    .await,
                Err(Error::Integrity)
            ));
        }
        binding
            .invalidate(&runtime, "runtime", &envelope.metadata.name)
            .unwrap();
        assert!(matches!(
            binding.invalidate(&runtime, "foreign", "model-key"),
            Err(Error::Denied)
        ));
    }
}

#[cfg(test)]
mod metadata_tests {
    use super::*;
    fn fixture() -> (StoreBinding, AdminGrant) {
        let scope = Scope {
            project: "p".into(),
            environment: "e".into(),
            application: "a".into(),
            tenant: "t".into(),
        };
        let grant = AdminGrant {
            actor: "operator".into(),
            scope: scope.clone(),
            names: (0..40).map(|number| format!("key-{number:02}")).collect(),
            operations: [AdminOperation::List].into(),
        };
        (StoreBinding::new(scope).unwrap(), grant)
    }
    fn rows(
        database: &rusqlite::Connection,
        binding: &StoreBinding,
        grant: &AdminGrant,
        after: &str,
    ) -> Value {
        let request = binding.list(grant, "operator", after).unwrap();
        let parameters = &request["statements"][0]["parameters"];
        let scripts = binding.sqlite_statements();
        let mut statement = database.prepare(&scripts["values_list"]).unwrap();
        let rows = statement
            .query_map(
                rusqlite::params![
                    parameters[0].as_str().unwrap(),
                    parameters[1].as_str().unwrap()
                ],
                |row| {
                    Ok(json!([
                        row.get::<_, String>(0)?,
                        row.get::<_, u64>(1)?,
                        row.get::<_, u64>(2)?,
                        row.get::<_, String>(3)?
                    ]))
                },
            )
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        json!({"results":[{"rows":rows}]})
    }
    #[test]
    fn real_sqlite_metadata_pages_never_select_payloads_or_cross_scope() {
        let (binding, grant) = fixture();
        let database = rusqlite::Connection::open_in_memory().unwrap();
        for name in [
            "values_create",
            "values_audit",
            "values_added",
            "values_changed",
        ] {
            database
                .execute_batch(&binding.sqlite_statements()[name])
                .unwrap();
        }
        // This isolated query test deliberately uses an opaque canary payload;
        // encryption is separately qualified through actual signed providers.
        for name in &grant.names {
            database.execute("INSERT INTO scoped_values(project,environment,application,tenant,name,record_revision,value_version,state,envelope,actor,operation) VALUES('p','e','a','t',?1,1,1,'present',?2,'operator','add')",rusqlite::params![name,"fixture-payload-never-projected"]).unwrap();
        }
        let first = binding
            .listed(
                &grant,
                "operator",
                "",
                &rows(&database, &binding, &grant, ""),
            )
            .unwrap();
        assert_eq!(first.records.len(), 32);
        assert_eq!(first.after.as_deref(), Some("key-31"));
        let after = first.after.as_deref().unwrap();
        let second = binding
            .listed(
                &grant,
                "operator",
                after,
                &rows(&database, &binding, &grant, after),
            )
            .unwrap();
        assert_eq!(second.records.len(), 8);
        assert!(second.after.is_none());
        assert!(
            !serde_json::to_string(&first)
                .unwrap()
                .contains("fixture-payload-never-projected")
        );
        let mut other_scope = grant.scope.clone();
        other_scope.environment = "other".into();
        let other = StoreBinding::new(other_scope.clone()).unwrap();
        let mut other_grant = grant;
        other_grant.scope = other_scope;
        assert!(
            other
                .listed(
                    &other_grant,
                    "operator",
                    "",
                    &rows(&database, &other, &other_grant, "")
                )
                .unwrap()
                .records
                .is_empty()
        );
    }
    #[test]
    fn list_authority_and_untrusted_projection_are_checked_independently() {
        let (binding, mut grant) = fixture();
        assert_eq!(binding.list(&grant, "foreign", ""), Err(Error::Denied));
        grant.operations.clear();
        assert_eq!(binding.list(&grant, "operator", ""), Err(Error::Denied));
        grant.operations.insert(AdminOperation::List);
        for forged in [
            json!([["foreign", 1, 1, "present"]]),
            json!([["key-01", 1, 2, "present"]]),
            json!([["key-01", 1, 1, "present", "payload"]]),
            json!([["key-01", 1, 1, "present"], ["key-01", 1, 1, "present"]]),
        ] {
            assert_eq!(
                binding.listed(
                    &grant,
                    "operator",
                    "",
                    &json!({"results":[{"rows":forged}]})
                ),
                Err(Error::Integrity)
            );
        }
    }
}
