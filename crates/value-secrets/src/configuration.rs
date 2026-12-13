//! Non-secret configuration records through the existing signed SQL capability.
//! These statements are installed by trusted native deployment code. Workers
//! receive only scoped configuration operations, never the SQL admin grants.
use fastgentic_provider_contracts::{
    ConfigError, ConfigRecord, ConfigScope, ConfigState, Resolution, RuntimeConfigGrant, Scope,
    config_admin::{self, Grant, Mutation, Operation},
    resolve_config,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const MAX_RECORD_BYTES: usize = 8192;
const NAMES: [&str; 8] = [
    "configuration_create",
    "configuration_audit",
    "configuration_added",
    "configuration_changed",
    "configuration_add",
    "configuration_change",
    "configuration_get",
    "configuration_list",
];

pub struct StoreBinding {
    scope: Scope,
    layers: Vec<ConfigScope>,
    layer_ids: Vec<String>,
}
impl StoreBinding {
    pub fn new(scope: Scope) -> Result<Self, ConfigError> {
        scope.validate()?;
        let layers = vec![
            ConfigScope::Platform {
                project: scope.project.clone(),
            },
            ConfigScope::Environment {
                project: scope.project.clone(),
                environment: scope.environment.clone(),
            },
            ConfigScope::Application {
                project: scope.project.clone(),
                environment: scope.environment.clone(),
                application: scope.application.clone(),
            },
            ConfigScope::TenantApplication {
                project: scope.project.clone(),
                environment: scope.environment.clone(),
                application: scope.application.clone(),
                tenant: scope.tenant.clone(),
            },
        ];
        let layer_ids = layers
            .iter()
            .map(|layer| serde_json::to_string(layer).map_err(|_| ConfigError::InvalidRecord))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            scope,
            layers,
            layer_ids,
        })
    }
    pub fn statement_names() -> &'static [&'static str] {
        &NAMES
    }
    /// Separate table and metadata-only audit; can share a project database with
    /// other application bindings. Every statement limits its permitted layers.
    pub fn sqlite_statements(&self) -> BTreeMap<String, String> {
        // Scope identifiers are already constrained to ASCII identifiers. JSON
        // punctuation cannot introduce a SQL quote into these trusted literals.
        let allowed = self
            .layer_ids
            .iter()
            .map(|id| format!("'{id}'"))
            .collect::<Vec<_>>()
            .join(",");
        let precedence = self
            .layer_ids
            .iter()
            .enumerate()
            .map(|(index, id)| format!("WHEN '{id}' THEN {index}"))
            .collect::<Vec<_>>()
            .join(" ");
        let trigger = |event: &str| {
            format!(
                "CREATE TRIGGER configuration_{event} AFTER {event} ON scoped_configuration BEGIN INSERT INTO configuration_events(scope,key,version,state,actor,operation) VALUES(NEW.scope,NEW.key,NEW.version,NEW.state,NEW.actor,NEW.operation); END"
            )
        };
        [
            (NAMES[0], "CREATE TABLE scoped_configuration(scope TEXT NOT NULL,key TEXT NOT NULL,version INTEGER NOT NULL CHECK(version>0),state TEXT NOT NULL CHECK(state IN ('value','removed')),record TEXT NOT NULL,actor TEXT NOT NULL,operation TEXT NOT NULL CHECK(operation IN ('add','update','remove')),PRIMARY KEY(scope,key))".into()),
            (NAMES[1], "CREATE TABLE configuration_events(sequence INTEGER PRIMARY KEY AUTOINCREMENT,scope TEXT NOT NULL,key TEXT NOT NULL,version INTEGER NOT NULL,state TEXT NOT NULL,actor TEXT NOT NULL,operation TEXT NOT NULL)".into()),
            (NAMES[2], trigger("INSERT")), (NAMES[3], trigger("UPDATE")),
            (NAMES[4], format!("INSERT INTO scoped_configuration(scope,key,version,state,record,actor,operation) SELECT ?1,?2,1,?3,?4,?5,'add' WHERE ?1 IN ({allowed}) ON CONFLICT(scope,key) DO NOTHING RETURNING version")),
            (NAMES[5], format!("UPDATE scoped_configuration SET version=?3,state=?4,record=?5,actor=?6,operation=?7 WHERE scope=?1 AND key=?2 AND scope IN ({allowed}) AND version=?8 AND ?3=?8+1 AND (?7='update' OR (?7='remove' AND state='value')) RETURNING version")),
            (NAMES[6], format!("SELECT scope,key,version,state,record FROM scoped_configuration WHERE key=?1 AND scope IN ({allowed}) ORDER BY CASE scope {precedence} ELSE -1 END DESC LIMIT 1")),
            (NAMES[7], format!("SELECT key,version,state FROM scoped_configuration WHERE scope=?1 AND key=?2 AND scope IN ({allowed})")),
        ].into_iter().map(|(name, sql)| (name.into(), sql)).collect()
    }
    pub fn postgres_statements(&self) -> Value {
        let mut statements = self.sqlite_statements();
        statements.insert(
            NAMES[0].into(),
            statements[NAMES[0]].replace("version INTEGER", "version BIGINT"),
        );
        statements.insert(NAMES[1].into(), "CREATE TABLE configuration_events(sequence BIGSERIAL PRIMARY KEY,scope TEXT NOT NULL,key TEXT NOT NULL,version BIGINT NOT NULL,state TEXT NOT NULL,actor TEXT NOT NULL,operation TEXT NOT NULL)".into());
        statements.insert(NAMES[2].into(), "CREATE FUNCTION configuration_audit() RETURNS trigger LANGUAGE plpgsql AS $fg_configuration$ BEGIN INSERT INTO configuration_events(scope,key,version,state,actor,operation) VALUES(NEW.scope,NEW.key,NEW.version,NEW.state,NEW.actor,NEW.operation); RETURN NEW; END; $fg_configuration$".into());
        statements.insert(NAMES[3].into(), "CREATE TRIGGER configuration_changed AFTER INSERT OR UPDATE ON scoped_configuration FOR EACH ROW EXECUTE FUNCTION configuration_audit()".into());
        statements
            .into_iter()
            .map(|(name, mut sql)| {
                for index in (1..=8).rev() {
                    sql = sql.replace(&format!("?{index}"), &format!("${index}"));
                }
                let columns = columns(&name);
                let read_only = name == NAMES[6] || name == NAMES[7];
                (
                    name,
                    json!({"sql":sql,"read_only":read_only,"columns":columns}),
                )
            })
            .collect::<serde_json::Map<_, _>>()
            .into()
    }
    /// Append to an existing schema only with an explicit operator-selected
    /// current/next version. Never silently downgrade or rewrite a database.
    pub fn migration(current: u32, next: u32) -> Result<Value, ConfigError> {
        if next != current.checked_add(1).ok_or(ConfigError::Exhausted)? {
            return Err(ConfigError::InvalidRequest);
        }
        Ok(
            json!({"schema_version":current,"migrate_to":next,"statements":NAMES[..4].iter().map(|name| query(name,vec![])).collect::<Vec<_>>()}),
        )
    }
    fn layer(&self, layer: &ConfigScope) -> Result<&str, config_admin::Error> {
        self.layers
            .iter()
            .position(|candidate| candidate == layer)
            .map(|index| self.layer_ids[index].as_str())
            .ok_or(config_admin::Error::Denied)
    }
    fn read_authority(&self, grant: &RuntimeConfigGrant, key: &str) -> Result<(), ConfigError> {
        if grant.scope != self.scope {
            return Err(ConfigError::Denied);
        }
        resolve_config(grant, &self.scope, key, &[]).map(|_| ())
    }
    pub fn get(
        &self,
        grant: &RuntimeConfigGrant,
        key: &str,
        schema: u32,
    ) -> Result<Value, ConfigError> {
        self.read_authority(grant, key)?;
        Ok(batch(schema, query(NAMES[6], vec![json!(key)])))
    }
    pub fn resolve(
        &self,
        grant: &RuntimeConfigGrant,
        key: &str,
        reply: &Value,
    ) -> Result<Resolution, ConfigError> {
        self.read_authority(grant, key)?;
        let rows = rows(reply)?;
        if rows.len() > 1 {
            return Err(ConfigError::Exhausted);
        }
        let mut records = Vec::new();
        for row in rows {
            let values = row
                .as_array()
                .filter(|row| row.len() == 5)
                .ok_or(ConfigError::InvalidRecord)?;
            let bytes = values[4]
                .as_str()
                .filter(|value| value.len() <= MAX_RECORD_BYTES)
                .ok_or(ConfigError::InvalidRecord)?;
            let record: ConfigRecord =
                serde_json::from_str(bytes).map_err(|_| ConfigError::InvalidRecord)?;
            let encoded_scope =
                serde_json::to_string(&record.scope).map_err(|_| ConfigError::InvalidRecord)?;
            let state = if record.state == ConfigState::Removed {
                "removed"
            } else {
                "value"
            };
            if values[3].as_str() != Some(state)
                || values[0].as_str() != Some(encoded_scope.as_str())
                || values[1].as_str() != Some(key)
                || values[2].as_u64() != Some(record.version)
                || record.key != key
                || !self.layers.contains(&record.scope)
                || record.version > i64::MAX as u64
            {
                return Err(ConfigError::InvalidRecord);
            }
            records.push(record);
        }
        resolve_config(grant, &self.scope, key, &records)
    }
    /// Generate a CAS after validating the authorized transition. `current`
    /// comes from an authoritative scoped read; the SQL version check resolves
    /// concurrent edits atomically and its trigger appends audit in that commit.
    pub fn change(
        &self,
        grant: &Grant,
        actor: &str,
        mutation: &Mutation,
        current: Option<&ConfigRecord>,
        schema: u32,
    ) -> Result<(ConfigRecord, Value), config_admin::Error> {
        let record = config_admin::next_record(grant, actor, &self.scope, mutation, current)?;
        let layer = self.layer(&record.scope)?;
        if record.version > i64::MAX as u64 {
            return Err(config_admin::Error::Exhausted);
        }
        let encoded =
            serde_json::to_string(&record).map_err(|_| config_admin::Error::InvalidRecord)?;
        if encoded.len() > MAX_RECORD_BYTES {
            return Err(config_admin::Error::Exhausted);
        }
        let state = if record.state == ConfigState::Removed {
            "removed"
        } else {
            "value"
        };
        let request = if record.version == 1 {
            query(
                NAMES[4],
                vec![
                    json!(layer),
                    json!(record.key),
                    json!(state),
                    json!(encoded),
                    json!(actor),
                ],
            )
        } else {
            query(
                NAMES[5],
                vec![
                    json!(layer),
                    json!(record.key),
                    json!(record.version),
                    json!(state),
                    json!(encoded),
                    json!(actor),
                    json!(if state == "removed" {
                        "remove"
                    } else {
                        "update"
                    }),
                    json!(record.version - 1),
                ],
            )
        };
        Ok((record, batch(schema, request)))
    }
    pub fn changed(record: &ConfigRecord, reply: &Value) -> Result<(), config_admin::Error> {
        let values = rows(reply).map_err(config_admin::Error::Value)?;
        if values.is_empty() {
            return Err(config_admin::Error::Conflict);
        }
        if values.len() != 1
            || values[0]
                .as_array()
                .is_none_or(|row| row.len() != 1 || row[0].as_u64() != Some(record.version))
        {
            return Err(config_admin::Error::InvalidRecord);
        }
        Ok(())
    }
    pub fn list(
        &self,
        grant: &Grant,
        actor: &str,
        key: &str,
        schema: u32,
    ) -> Result<Value, config_admin::Error> {
        grant.authorize(actor, &grant.scope, key, Operation::List)?;
        let layer = self.layer(&grant.scope)?;
        Ok(batch(
            schema,
            query(NAMES[7], vec![json!(layer), json!(key)]),
        ))
    }
    /// Metadata only; list grants never expose a stored configuration value.
    pub fn listed(
        &self,
        grant: &Grant,
        actor: &str,
        key: &str,
        reply: &Value,
    ) -> Result<Vec<Value>, config_admin::Error> {
        grant.authorize(actor, &grant.scope, key, Operation::List)?;
        self.layer(&grant.scope)?;
        let values = rows(reply).map_err(config_admin::Error::Value)?;
        if values.len() > 1 {
            return Err(config_admin::Error::InvalidRecord);
        }
        values.iter().map(|row| {
            let row = row.as_array().filter(|r| r.len()==3).ok_or(config_admin::Error::InvalidRecord)?;
            if row[0].as_str()!=Some(key) || row[1].as_u64().is_none_or(|v| v==0 || v>i64::MAX as u64) || !matches!(row[2].as_str(),Some("value"|"removed")) { return Err(config_admin::Error::InvalidRecord); }
            Ok(json!({"schema_version":1,"scope":grant.scope,"key":key,"version":row[1],"state":row[2]}))
        }).collect()
    }
}
fn columns(name: &str) -> Vec<(&'static str, &'static str)> {
    match name {
        "configuration_add" | "configuration_change" => vec![("version", "integer")],
        "configuration_get" => vec![
            ("scope", "text"),
            ("key", "text"),
            ("version", "integer"),
            ("state", "text"),
            ("record", "text"),
        ],
        "configuration_list" => vec![("key", "text"), ("version", "integer"), ("state", "text")],
        _ => vec![],
    }
}
fn query(name: &str, params: Vec<Value>) -> Value {
    json!({"statement":name,"parameters":params,"read_only":name==NAMES[6]||name==NAMES[7],"columns":columns(name)})
}
fn batch(schema: u32, query: Value) -> Value {
    json!({"schema_version":schema,"statements":[query]})
}
fn rows(reply: &Value) -> Result<&Vec<Value>, ConfigError> {
    let results = reply
        .get("results")
        .and_then(Value::as_array)
        .filter(|r| r.len() == 1)
        .ok_or(ConfigError::Unavailable)?;
    results[0]
        .get("rows")
        .and_then(Value::as_array)
        .ok_or(ConfigError::Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fastgentic_provider_contracts::config_admin::Change;
    use rusqlite::{
        Connection,
        types::{Value as SqlValue, ValueRef},
    };
    fn fixture() -> (StoreBinding, Grant, RuntimeConfigGrant) {
        let scope = Scope {
            project: "project".into(),
            environment: "production".into(),
            application: "review".into(),
            tenant: "acme".into(),
        };
        let binding = StoreBinding::new(scope.clone()).unwrap();
        let admin = Grant {
            actor: "operator".into(),
            scope: binding.layers[3].clone(),
            keys: ["model.review".into()].into(),
            operations: [
                Operation::Add,
                Operation::Update,
                Operation::Remove,
                Operation::List,
            ]
            .into(),
        };
        let runtime = RuntimeConfigGrant {
            scope,
            allowed_keys: ["model.review".into()].into(),
        };
        (binding, admin, runtime)
    }
    // Isolated actual SQLite statement execution. Signed-P3 routing is qualified
    // separately; this does not impersonate the provider or execution engine.
    fn run(connection: &Connection, binding: &StoreBinding, request: Value) -> Value {
        let sql = binding.sqlite_statements();
        let results = request["statements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| {
                let statement = q["statement"].as_str().unwrap();
                let params = q["parameters"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| match v {
                        Value::String(s) => SqlValue::Text(s.clone()),
                        Value::Number(n) => SqlValue::Integer(n.as_i64().unwrap()),
                        _ => panic!("unexpected SQL parameter"),
                    })
                    .collect::<Vec<_>>();
                let mut statement = connection.prepare(&sql[statement]).unwrap();
                let count = statement.column_count();
                let rows = statement
                    .query_map(rusqlite::params_from_iter(params), |row| {
                        (0..count)
                            .map(|i| {
                                Ok(match row.get_ref(i)? {
                                    ValueRef::Text(s) => json!(std::str::from_utf8(s).unwrap()),
                                    ValueRef::Integer(v) => json!(v),
                                    _ => panic!("unexpected SQLite result"),
                                })
                            })
                            .collect::<rusqlite::Result<Vec<_>>>()
                    })
                    .unwrap()
                    .map(Result::unwrap)
                    .collect::<Vec<_>>();
                json!({"rows":rows})
            })
            .collect::<Vec<_>>();
        json!({"results":results})
    }
    #[test]
    fn actual_sqlite_configuration_cas_precedence_tombstones_and_metadata_audit() {
        let (binding, mut admin, runtime) = fixture();
        let db = Connection::open_in_memory().unwrap();
        for name in &NAMES[..4] {
            db.execute_batch(&binding.sqlite_statements()[*name])
                .unwrap();
        }
        let mut changed = Vec::new();
        for layer in [0, 1, 2, 3] {
            admin.scope = binding.layers[layer].clone();
            let mutation = Mutation {
                schema_version: 1,
                scope: admin.scope.clone(),
                key: "model.review".into(),
                expected_version: None,
                change: Change::Add {
                    value: json!({"model":format!("layer-{layer}")}),
                },
            };
            let (record, q) = binding
                .change(&admin, "operator", &mutation, None, 1)
                .unwrap();
            let reply = run(&db, &binding, q.clone());
            StoreBinding::changed(&record, &reply).unwrap();
            assert_eq!(
                StoreBinding::changed(&record, &run(&db, &binding, q)),
                Err(config_admin::Error::Conflict)
            );
            let reply = run(
                &db,
                &binding,
                binding.get(&runtime, "model.review", 1).unwrap(),
            );
            assert!(
                matches!(binding.resolve(&runtime,"model.review",&reply).unwrap(),Resolution::Value {value,..} if value["model"]==format!("layer-{layer}"))
            );
            changed.push(record);
        }
        let current = changed.pop().unwrap();
        let mutation = Mutation {
            schema_version: 1,
            scope: admin.scope.clone(),
            key: "model.review".into(),
            expected_version: Some(1),
            change: Change::Remove,
        };
        let (removed, q) = binding
            .change(&admin, "operator", &mutation, Some(&current), 1)
            .unwrap();
        StoreBinding::changed(&removed, &run(&db, &binding, q.clone())).unwrap();
        assert_eq!(
            StoreBinding::changed(&removed, &run(&db, &binding, q)),
            Err(config_admin::Error::Conflict)
        );
        let reply = run(
            &db,
            &binding,
            binding.get(&runtime, "model.review", 1).unwrap(),
        );
        assert!(
            matches!(binding.resolve(&runtime,"model.review",&reply).unwrap(),Resolution::Removed {source} if source.version==2)
        );
        let listed = binding
            .listed(
                &admin,
                "operator",
                "model.review",
                &run(
                    &db,
                    &binding,
                    binding.list(&admin, "operator", "model.review", 1).unwrap(),
                ),
            )
            .unwrap();
        assert_eq!(listed[0]["state"], "removed");
        assert!(!listed[0].to_string().contains("layer-"));
        assert_eq!(
            db.query_row("SELECT count(*) FROM configuration_events", [], |row| row
                .get::<_, i64>(
                0
            ))
            .unwrap(),
            5
        );
        let mut foreign = runtime.clone();
        foreign.scope.tenant = "foreign".into();
        assert!(matches!(
            binding.get(&foreign, "model.review", 1),
            Err(ConfigError::Denied)
        ));
        assert!(matches!(
            binding.list(&admin, "foreign", "model.review", 1),
            Err(config_admin::Error::Denied)
        ));
        let foreign_binding = StoreBinding::new(foreign.scope.clone()).unwrap();
        let reply = run(
            &db,
            &foreign_binding,
            foreign_binding.get(&foreign, "model.review", 1).unwrap(),
        );
        assert!(
            matches!(foreign_binding.resolve(&foreign,"model.review",&reply).unwrap(),Resolution::Value {value,..} if value["model"]=="layer-2")
        );
    }
    #[test]
    fn configuration_rejects_credential_fields_and_inconsistent_or_foreign_database_rows() {
        let (binding, admin, runtime) = fixture();
        let mutation = Mutation {
            schema_version: 1,
            scope: admin.scope.clone(),
            key: "model.review".into(),
            expected_version: None,
            change: Change::Add {
                value: json!({"api_key":"fixture-credential-not-configuration"}),
            },
        };
        assert!(
            binding
                .change(&admin, "operator", &mutation, None, 1)
                .is_err()
        );
        let record = ConfigRecord {
            schema_version: 1,
            key: "model.review".into(),
            scope: admin.scope.clone(),
            version: 1,
            state: ConfigState::Value {
                value: json!({"model":"safe"}),
            },
        };
        let encoded = serde_json::to_string(&record).unwrap();
        for row in [
            json!(["foreign-scope", "model.review", 1, encoded]),
            json!([binding.layer_ids[3], "other", 1, encoded]),
            json!([binding.layer_ids[3], "model.review", 2, encoded]),
            json!([encoded]),
        ] {
            assert!(
                binding
                    .resolve(
                        &runtime,
                        "model.review",
                        &json!({"results":[{"rows":[row]}]})
                    )
                    .is_err()
            );
        }
        assert!(StoreBinding::migration(1, 1).is_err());
        assert!(StoreBinding::migration(u32::MAX, 0).is_err());
        let request = binding.get(&runtime, "model.review", 1).unwrap();
        assert!(request["statements"][0]["read_only"].as_bool().unwrap());
    }
}
