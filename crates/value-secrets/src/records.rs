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
