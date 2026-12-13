//! Ciphertext-only requests for the existing signed SQL provider. These are
//! native credential-service operations; no plaintext/DEK belongs in this API.
use crate::{Envelope, Error};
use fastgentic_provider_contracts::{
    Scope, identifier,
    value_secrets::{AdminGrant, AdminOperation, Metadata, RuntimeGrant, State},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
const STATEMENTS: [&str; 9] = [
    "values_create",
    "values_audit",
    "values_added",
    "values_changed",
    "values_add",
    "values_change",
    "values_rewrap",
    "values_get",
    "values_events",
];
/// A database/binding is installed for one exact full scope. SQL constraints
/// enforce that boundary as well as the caller's native authorization checks.
pub struct StoreBinding {
    scope: Scope,
}
impl StoreBinding {
    pub fn new(scope: Scope) -> Result<Self, Error> {
        scope.validate().map_err(|_| Error::InvalidInput)?;
        Ok(Self { scope })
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
                "values_add" | "values_change" | "values_rewrap" => vec![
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
                _ => vec![],
            };
            let read_only = matches!(name.as_str(), "values_get" | "values_events");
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
        Ok(current(query(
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
        Ok(current(query(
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
        Ok(current(query(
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
        Ok(current(query(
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
        F: FnOnce(Value) -> Fut,
        Fut: std::future::Future<Output = Result<Value, Error>>,
        T: FnOnce() -> Result<zeroize::Zeroizing<String>, Error>,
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
        let reply = dispatch(request).await?;
        let Some(envelope) = self.runtime_envelope(runtime, actor, name, &reply)? else {
            return Ok(None);
        };
        provider
            .open(decryption, actor, &envelope.metadata, &envelope, token)
            .await
            .map(Some)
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
        Ok(current(query(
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
fn query(
    statement: &str,
    parameters: Vec<Value>,
    read_only: bool,
    columns: &[(&str, &str)],
) -> Value {
    json!({"statement":statement,"parameters":parameters,"read_only":read_only,"columns":columns})
}

fn current(query: Value) -> Value {
    json!({"schema_version":1,"statements":[query]})
}

#[cfg(test)]
mod runtime_reply_tests {
    use super::*;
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
    #[test]
    fn malformed_rows_cannot_resurrect_or_rebind_a_secret() {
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
        let encoded = serde_json::to_string(&envelope).unwrap();
        let valid = json!({"results":[{"rows":[[2,1,"present",encoded]]}]});
        assert!(
            binding
                .runtime_envelope(&grant, "runtime", "model-key", &valid)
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
                binding.runtime_envelope(&grant, "runtime", "model-key", &reply),
                Err(Error::Integrity)
            ));
        }
        for reply in [
            json!({"results":[{"rows":[]}]}),
            json!({"results":[{"rows":[[3,2,"removed",""]]}]}),
        ] {
            assert!(
                binding
                    .runtime_envelope(&grant, "runtime", "model-key", &reply)
                    .unwrap()
                    .is_none()
            );
            assert!(matches!(
                binding.runtime_envelope(&grant, "revoked", "model-key", &reply),
                Err(Error::Denied)
            ));
        }
    }
}
