//! Portable record plans. A grant authorizes one exact plan, never arbitrary SQL.
use crate::{Fields, Ty, Vars, check, rules};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
mod transition;
type Mapping = BTreeMap<String, String>;
pub type Rows = Vec<Vec<Value>>;
/// One lookahead row must fit within both providers' query budgets.
pub const MAX_STABLE_ROWS: usize = 100;
pub trait Database {
    fn query(&mut self, sql: &str, args: &[Value]) -> Result<Rows>;
    fn postgres(&self) -> bool;
}
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Denied,
    Conflict,
    Incompatible,
    Limit,
    Unavailable,
}
use Error::*;
pub type Result<T> = std::result::Result<T, Error>;
#[derive(Deserialize, Serialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct UniqueKey {
    columns: BTreeSet<String>,
    #[serde(default)]
    active: Option<String>,
}
#[derive(Deserialize, Serialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Entity {
    // Empty for older plans. Preserve their signed grant and schema digests.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    unique_keys: BTreeMap<String, UniqueKey>,
    fields: Fields,
    #[serde(default)]
    unique: BTreeSet<String>,
    #[serde(default)]
    indexes: BTreeSet<String>,
    #[serde(default)]
    references: Mapping,
    #[serde(default)]
    invariant: Option<String>,
}
#[derive(Deserialize, Serialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Schema {
    // The physical principal column is either a private actor or an
    // authorized case key for the entire namespace, never a mix.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    shared_cases: bool,
    version: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    backfill: BTreeMap<String, Mapping>,
    entities: BTreeMap<String, Entity>,
}
#[derive(Deserialize, Serialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    namespace: String,
    history: Vec<Schema>,
    operation: Operation,
}
#[derive(Deserialize, Serialize, Debug)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Operation {
    Transition {
        spec: Box<transition::Transition>,
    },
    Migrate {
        dry_run: bool,
    },
    Transaction {
        changes: Vec<Change>,
    },
    Get {
        entity: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key_input: Option<String>,
        projection: Mapping,
    },
    List {
        entity: String,
        projection: Mapping,
        #[serde(default)]
        filters: Mapping,
        search: Option<String>,
        sort: String,
        descending: bool,
        size: u8,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        stable: bool,
    },
    Report {
        entity: String,
        amount: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        group: Option<ReportGroup>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        stable: bool,
        #[serde(default)]
        filters: Mapping,
    },
}
#[derive(Deserialize, Serialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct ReportGroup {
    unit: String,
    by: String,
    size: u8,
}
#[derive(Deserialize, Serialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Change {
    entity: String,
    id: String,
    revision: Option<String>,
    // Omit absent guards from the signed representation of pre-existing plans.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    when: Option<String>,
    #[serde(default)]
    values: Mapping,
    #[serde(default)]
    finalize: bool,
    #[serde(default)]
    delete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub records: Plan,
    pub arguments: Vars,
    // A completed empty read can be journalled without treating the
    // provider call as an uncertain effect. Existing callers retain Conflict.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub missing_as_null: bool,
}
#[derive(Debug)]
pub struct Contract {
    pub inputs: Fields,
    pub outputs: Fields,
    pub page: Option<u8>,
    pub stable: bool,
}
fn name(s: &str) -> bool {
    (1..=20).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}
fn hash(x: &impl Serialize) -> Result<String> {
    Ok(hex::encode(Sha256::digest(
        serde_json::to_vec(x).map_err(|_| Invalid)?,
    )))
}
fn field(fields: &mut Fields, k: &str, ty: Ty) -> Result<()> {
    if !name(k) || fields.insert(k.into(), ty).is_some_and(|old| old != ty) {
        return Err(Invalid);
    }
    Ok(())
}
fn rule(source: &str) -> rules::Bindings {
    [(
        "valid".into(),
        rules::Rule::Cel {
            source: source.into(),
        },
    )]
    .into()
}
impl Change {
    fn predicate<'a>(
        &self,
        entity: &Entity,
        bindings: &'a rules::Bindings,
    ) -> Result<rules::Plan<'a>> {
        let mut fields = Fields::from([("record_id".into(), Ty::Text)]);
        for (name, ty) in &entity.fields {
            if self.revision.is_some() {
                fields.insert(format!("before_{name}"), *ty);
            }
            if !self.delete {
                fields.insert(format!("after_{name}"), *ty);
            }
        }
        let known = fields.keys().cloned().collect();
        fields.insert("valid".into(), Ty::Boolean);
        rules::prepare(1, bindings, &fields, &known).map_err(|_| Invalid)
    }
}
impl Entity {
    fn ty(&self, col: &str) -> Result<Ty> {
        match col {
            "id" => Ok(Ty::Text),
            "revision" => Ok(Ty::Integer),
            "finalized" => Ok(Ty::Boolean),
            _ => self.fields.get(col).copied().ok_or(Invalid),
        }
    }
    fn validate(&self, schema: &Schema) -> Result<()> {
        if self.fields.is_empty()
            || self.fields.len() > 20
            || self.fields.iter().any(|(k, t)| {
                !name(k)
                    || matches!(k.as_str(), "id" | "revision" | "finalized" | "valid")
                    || *t == Ty::Integers
            })
            || self
                .indexes
                .union(&self.unique)
                .any(|c| !self.fields.contains_key(c))
            || self.unique_keys.len() > 8
            || self.unique_keys.iter().any(|(label, key)| {
                !name(label)
                    || key.columns.is_empty()
                    || key.columns.len() > 4
                    || key
                        .columns
                        .iter()
                        .any(|field| !self.fields.contains_key(field))
                    || key.active.as_ref().is_some_and(|field| {
                        self.fields.get(field) != Some(&Ty::Boolean) || key.columns.contains(field)
                    })
            })
            || self.references.iter().any(|(c, e)| {
                self.fields.get(c) != Some(&Ty::Text) || !schema.entities.contains_key(e)
            })
        {
            return Err(Invalid);
        }
        if let Some(source) = &self.invariant {
            let mut fields = self.fields.clone();
            fields.insert("valid".into(), Ty::Boolean);
            rules::prepare(
                1,
                &rule(source),
                &fields,
                &self.fields.keys().cloned().collect(),
            )
            .map_err(|_| Invalid)?;
        }
        Ok(())
    }
    fn check_row(&self, values: &Vars) -> Result<()> {
        if !check(&self.fields, values) {
            return Err(Invalid);
        }
        if let Some(source) = &self.invariant {
            let mut fields = self.fields.clone();
            fields.insert("valid".into(), Ty::Boolean);
            let bindings = rule(source);
            let plan = rules::prepare(
                1,
                &bindings,
                &fields,
                &self.fields.keys().cloned().collect(),
            )
            .map_err(|_| Invalid)?;
            if plan.evaluate(values, &mut 1).map_err(|_| Invalid)?["valid"] != true {
                return Err(Conflict);
            }
        }
        Ok(())
    }
}
impl Plan {
    pub fn grant(&self) -> Result<String> {
        Ok(format!("sql:plan:{}", hash(self)?))
    }
    pub fn requires_membership(&self) -> bool {
        self.history
            .last()
            .is_some_and(|schema| schema.shared_cases)
            && !matches!(self.operation, Operation::Migrate { .. })
    }
    /// Bind membership and the exact permitted operation together so
    /// grants for separate cases cannot be combined to widen a projection.
    pub fn case_grant(&self, case: &str) -> Result<String> {
        if !self.latest()?.shared_cases
            || matches!(self.operation, Operation::Migrate { .. })
            || case.is_empty()
            || case.len() > 64
            || !case
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
        {
            return Err(Invalid);
        }
        Ok(format!("sql:case:{}", hash(&(self, case))?))
    }
    fn latest(&self) -> Result<&Schema> {
        self.history.last().ok_or(Invalid)
    }
    pub fn contract(&self) -> Result<Contract> {
        if !name(&self.namespace) || self.history.len() > 8 {
            return Err(Invalid);
        }
        for (i, s) in self.history.iter().enumerate() {
            if s.version as usize != i + 1 || s.entities.is_empty() || s.entities.len() > 12 {
                return Err(Invalid);
            }
            for (k, e) in &s.entities {
                if !name(k) {
                    return Err(Invalid);
                }
                e.validate(s)?;
            }
            // A backfill can initialize a new column only, never overwrite data.
            for (entity, copies) in &s.backfill {
                let old = self
                    .history
                    .get(i.checked_sub(1).ok_or(Invalid)?)
                    .and_then(|prev| prev.entities.get(entity))
                    .ok_or(Invalid)?;
                let new = s.entities.get(entity).ok_or(Invalid)?;
                for (dest, src) in copies {
                    if old.fields.contains_key(dest)
                        || !old.fields.contains_key(src)
                        || new.fields.get(dest) != old.fields.get(src)
                    {
                        return Err(Incompatible);
                    }
                }
            }
            let mut ready = BTreeSet::new();
            while ready.len() < s.entities.len() {
                let prior = ready.len();
                for (key, e) in &s.entities {
                    if e.references.values().all(|k| ready.contains(k)) {
                        ready.insert(key.clone());
                    }
                }
                if prior == ready.len() {
                    return Err(Invalid);
                }
            }
            if i > 0 {
                for (k, old) in &self.history[i - 1].entities {
                    let next = s.entities.get(k).ok_or(Incompatible)?;
                    if s.shared_cases != self.history[i - 1].shared_cases
                        || old.unique != next.unique
                        || old
                            .unique_keys
                            .iter()
                            .any(|(k, v)| next.unique_keys.get(k) != Some(v))
                        || old.references != next.references
                        || old.invariant != next.invariant
                        || !old.indexes.is_subset(&next.indexes)
                        || old
                            .fields
                            .iter()
                            .any(|(f, t)| next.fields.get(f) != Some(t))
                    {
                        return Err(Incompatible);
                    }
                }
            }
        }
        let entities = &self.latest()?.entities;
        let mut inputs = Fields::new();
        let mut outputs = Fields::new();
        let mut page = None;
        match &self.operation {
            Operation::Migrate { .. } => {
                outputs.insert("version".into(), Ty::Integer);
                outputs.insert("pending".into(), Ty::Integer);
            }
            Operation::Transition { spec } => spec.contract(entities, &mut inputs, &mut outputs)?,
            Operation::Transaction { changes } => {
                if changes.is_empty() || changes.len() > 16 {
                    return Err(Invalid);
                }
                field(&mut inputs, "request_id", Ty::Text)?;
                for c in changes {
                    let e = entities.get(&c.entity).ok_or(Invalid)?;
                    if let Some(source) = &c.when {
                        c.predicate(e, &rule(source))?;
                    }
                    field(&mut inputs, &c.id, Ty::Text)?;
                    if let Some(r) = &c.revision {
                        field(&mut inputs, r, Ty::Integer)?
                    }
                    if c.delete {
                        if c.finalize || !c.values.is_empty() || c.revision.is_none() {
                            return Err(Invalid);
                        }
                    } else {
                        if c.values.keys().ne(e.fields.keys()) {
                            return Err(Invalid);
                        }
                        for (col, arg) in &c.values {
                            field(&mut inputs, arg, e.fields[col])?
                        }
                    }
                }
                outputs.insert("committed".into(), Ty::Boolean);
            }
            Operation::Get {
                entity, projection, ..
            }
            | Operation::List {
                entity, projection, ..
            } => {
                let e = entities.get(entity).ok_or(Invalid)?;
                if projection.is_empty() || projection.len() > 24 {
                    return Err(Invalid);
                }
                for (alias, col) in projection {
                    field(&mut outputs, alias, e.ty(col)?)?
                }
                if let Operation::List {
                    sort, size, search, ..
                } = &self.operation
                {
                    if !(1..=25).contains(size) {
                        return Err(Invalid);
                    }
                    e.ty(sort)?;
                    if let Some(col) = search {
                        if e.ty(col)? != Ty::Text {
                            return Err(Invalid);
                        }
                        field(&mut inputs, "search", Ty::Text)?;
                    }
                    field(&mut inputs, "offset", Ty::Integer)?;
                    page = Some(*size);
                } else if let Operation::Get { key_input, .. } = &self.operation {
                    field(&mut inputs, key_input.as_deref().unwrap_or("id"), Ty::Text)?
                }
            }
            Operation::Report {
                entity,
                amount,
                group,
                filters,
                ..
            } => {
                if let Some(g) = group {
                    let e = entities.get(entity).ok_or(Invalid)?;
                    if !(1..=8).contains(&g.size)
                        || g.unit == g.by
                        || e.fields.get(&g.unit) != Some(&Ty::Text)
                        || e.fields.get(&g.by) != Some(&Ty::Text)
                        || filters.values().any(|v| v == "offset")
                    {
                        return Err(Invalid);
                    }
                    field(&mut inputs, "offset", Ty::Integer)?;
                    outputs.insert("unit".into(), Ty::Text);
                    outputs.insert("group".into(), Ty::Text);
                    outputs.insert("groups".into(), Ty::Integer);
                    page = Some(g.size);
                }
                if entities.get(entity).ok_or(Invalid)?.fields.get(amount) != Some(&Ty::Integer) {
                    return Err(Invalid);
                }
                outputs.insert("count".into(), Ty::Integer);
                outputs.insert("total".into(), Ty::Integer);
            }
        }
        let mut stable = false;
        if let Operation::List {
            entity,
            filters,
            stable: requested,
            ..
        }
        | Operation::Report {
            entity,
            filters,
            stable: requested,
            ..
        } = &self.operation
        {
            stable = *requested;
            if stable {
                if page.is_none()
                    || filters
                        .values()
                        .any(|v| matches!(v.as_str(), "offset" | "snapshot"))
                {
                    return Err(Invalid);
                }
                field(&mut inputs, "snapshot", Ty::Text)?;
            }
            for (col, arg) in filters {
                field(&mut inputs, arg, entities[entity].ty(col)?)?
            }
        }
        if self.latest()?.shared_cases && !matches!(self.operation, Operation::Migrate { .. }) {
            if inputs.contains_key("case_id") {
                return Err(Invalid);
            }
            field(&mut inputs, "case_id", Ty::Text)?;
        }
        if inputs.len() > 64 {
            return Err(Limit);
        }
        Ok(Contract {
            inputs,
            outputs,
            page,
            stable,
        })
    }
    fn prefix(&self) -> String {
        format!("fg{}{}", self.namespace.len(), self.namespace)
    }
    fn table(&self, entity: &str) -> String {
        format!("{}_e_{entity}", self.prefix())
    }
}
fn column(name: &str) -> String {
    format!("c_{name}")
}
fn sql_type(ty: Ty, pg: bool) -> &'static str {
    match ty {
        Ty::Text if pg => "TEXT COLLATE \"C\" NOT NULL DEFAULT ''",
        Ty::Text => "TEXT NOT NULL DEFAULT ''",
        _ => "BIGINT NOT NULL DEFAULT 0",
    }
}
fn bind(v: &Value) -> Value {
    if let Some(b) = v.as_bool() {
        json!(i64::from(b))
    } else {
        v.clone()
    }
}
fn decode(v: &Value, ty: Ty) -> Result<Value> {
    match (ty, v.as_i64()) {
        (Ty::Boolean, Some(0 | 1)) => Ok(json!(v == 1)),
        _ if ty.fits(v) => Ok(v.clone()),
        _ => Err(Incompatible),
    }
}
impl Plan {
    fn migrate(&self, db: &mut impl Database, dry: bool) -> Result<Value> {
        let meta = format!("{}_schema", self.prefix());
        let out = format!("{}_outbox", self.prefix());
        db.query(
            &format!(
                "CREATE TABLE IF NOT EXISTS {meta}(version BIGINT PRIMARY KEY,digest TEXT NOT NULL)"
            ),
            &[],
        )?;
        if db.postgres() {
            db.query(&format!("LOCK TABLE {meta} IN ACCESS EXCLUSIVE MODE"), &[])?;
        }
        db.query(&format!("CREATE TABLE IF NOT EXISTS {out}(tenant TEXT,principal TEXT,request_id TEXT,digest TEXT NOT NULL,payload TEXT NOT NULL,PRIMARY KEY(tenant,principal,request_id))"),&[])?;
        // A stale revision must never match a different generation of a deleted ID.
        db.query(&format!("CREATE TABLE IF NOT EXISTS {}_ids(tenant TEXT,principal TEXT,entity TEXT,record_id TEXT,PRIMARY KEY(tenant,principal,entity,record_id))",self.prefix()),&[])?;
        let applied = db.query(
            &format!("SELECT version,digest FROM {meta} ORDER BY version"),
            &[],
        )?;
        if applied.len() > self.history.len() {
            return Err(Incompatible);
        }
        for (i, s) in self.history.iter().enumerate() {
            let pin = hash(&s)?;
            if let Some(row) = applied.get(i) {
                if row != &vec![json!(s.version), json!(pin)] {
                    return Err(Incompatible);
                }
                continue;
            }
            let mut remaining: BTreeSet<_> = s.entities.keys().collect();
            while !remaining.is_empty() {
                let key = *remaining
                    .iter()
                    .find(|k| {
                        s.entities[**k]
                            .references
                            .values()
                            .all(|v| !remaining.contains(v))
                    })
                    .ok_or(Invalid)?;
                remaining.remove(key);
                let e = &s.entities[key];
                let table = self.table(key);
                let old = i
                    .checked_sub(1)
                    .and_then(|n| self.history[n].entities.get(key));
                let identity = "tenant,principal";
                let text = sql_type(Ty::Text, db.postgres());
                let mut defs = vec![format!(
                    "tenant {text},principal {text},c_id {text},c_revision BIGINT NOT NULL,c_finalized BIGINT NOT NULL"
                )];
                for (col, ty) in &e.fields {
                    let def = format!("{} {}", column(col), sql_type(*ty, db.postgres()));
                    if let Some(prev) = old {
                        if !prev.fields.contains_key(col) {
                            db.query(&format!("ALTER TABLE {table} ADD COLUMN {def}"), &[])?;
                            if let Some(src) =
                                s.backfill.get(key).and_then(|copies| copies.get(col))
                            {
                                db.query(
                                    &format!("UPDATE {table} SET {}={}", column(col), column(src)),
                                    &[],
                                )?;
                            }
                        }
                    } else {
                        defs.push(def)
                    }
                }
                if old.is_none() {
                    defs.push(format!("PRIMARY KEY({identity},c_id)"));
                    for col in &e.unique {
                        defs.push(format!("UNIQUE({identity},{})", column(col)))
                    }
                    for (col, target) in &e.references {
                        defs.push(format!(
                            "FOREIGN KEY({identity},{}) REFERENCES {}({identity},c_id)",
                            column(col),
                            self.table(target)
                        ));
                    }
                    db.query(&format!("CREATE TABLE {table}({})", defs.join(",")), &[])?;
                }
                // Names and columns are validated identifiers. The only
                // predicate is a typed boolean flag, never caller SQL.
                for (label, key) in &e.unique_keys {
                    if old.is_some_and(|prev| prev.unique_keys.contains_key(label)) {
                        continue;
                    }
                    let idx = hash(&(&table, label, key))?;
                    let fields = key
                        .columns
                        .iter()
                        .map(|k| column(k))
                        .collect::<Vec<_>>()
                        .join(",");
                    let predicate = key
                        .active
                        .as_ref()
                        .map_or_else(String::new, |flag| format!(" WHERE {}=1", column(flag)));
                    db.query(&format!("CREATE UNIQUE INDEX fg_u_{} ON {table}({identity},{fields}){predicate}",&idx[..40]),&[])?;
                }
                for col in &e.indexes {
                    if old.is_some_and(|prev| prev.indexes.contains(col)) {
                        continue;
                    }
                    let idx = hash(&(&table, col))?;
                    db.query(
                        &format!(
                            "CREATE INDEX fg_i_{} ON {table}({identity},{},c_id)",
                            &idx[..40],
                            column(col)
                        ),
                        &[],
                    )?;
                }
            }
            db.query(
                &format!("INSERT INTO {meta} VALUES($1,$2)"),
                &[json!(s.version), json!(pin)],
            )?;
        }
        Ok(
            json!({"version":self.latest()?.version,"pending":if dry{self.history.len()-applied.len()}else{0}}),
        )
    }
}
// A continuation checks the exact ordered, visible result in one read.
// No cross-request transaction or database-wide change counter is needed.
struct Page {
    size: usize,
    offset: usize,
    stable: bool,
}
impl Page {
    fn new(args: &Vars, size: u8, stable: bool) -> Result<Self> {
        let offset = args["offset"]
            .as_u64()
            .filter(|n| *n <= 1_000_000)
            .ok_or(Invalid)? as usize;
        if stable {
            let token = args["snapshot"].as_str().ok_or(Invalid)?;
            if !(offset == 0 && token.is_empty())
                && (token.len() != 64
                    || !token
                        .bytes()
                        .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)))
            {
                return Err(Invalid);
            }
        }
        Ok(Self {
            size: size.into(),
            offset,
            stable,
        })
    }
    fn limit(&self, params: &mut Vec<Value>) -> String {
        if self.stable {
            format!("LIMIT {}", MAX_STABLE_ROWS + 1)
        } else {
            params.push(json!(self.offset));
            format!("LIMIT {} OFFSET ${}", self.size + 1, params.len())
        }
    }
    // A completed read can require a new traversal. Keep this known outcome
    // distinct from failed provider calls whose effects require reconciliation.
    fn response<T: Serialize>(
        &self,
        req: &Request,
        tenant: &str,
        actor: &str,
        mut rows: Vec<T>,
    ) -> Result<Value> {
        let mut result = match self.select(req, tenant, actor, &mut rows) {
            Err(Conflict) if self.stable => return Ok(json!({"restart":"conflict"})),
            Err(Limit) if self.stable => return Ok(json!({"restart":"limit"})),
            result => result?,
        };
        result["rows"] = json!(rows);
        Ok(result)
    }
    fn select<T: Serialize>(
        &self,
        req: &Request,
        tenant: &str,
        actor: &str,
        rows: &mut Vec<T>,
    ) -> Result<Value> {
        let total = rows.len();
        let mut response = json!({"more":total > self.size});
        if self.stable {
            if total > MAX_STABLE_ROWS {
                return Err(Limit);
            }
            let mut inputs = req.arguments.clone();
            let previous = inputs.remove("snapshot").ok_or(Invalid)?;
            inputs.remove("offset");
            let token = hash(&(tenant, actor, &req.records, inputs, &*rows))?;
            if previous != "" && previous != token {
                return Err(Conflict);
            }
            response = json!({"snapshot":token,"total":total,"limit":self.size,
                "offset":self.offset,"more":total > self.offset + self.size});
            rows.drain(..self.offset.min(total));
        }
        rows.truncate(self.size);
        Ok(response)
    }
}
impl Request {
    pub fn authorize(&self, scopes: &[String]) -> Result<bool> {
        if self.missing_as_null && !matches!(self.records.operation, Operation::Get { .. }) {
            return Err(Invalid);
        }
        let contract = self.records.contract()?;
        if !check(&contract.inputs, &self.arguments)
            || self.arguments.values().any(|v| {
                v.as_str()
                    .is_some_and(|s| s.contains('\0') || s.len() > 512)
            })
        {
            return Err(Invalid);
        }
        if contract.stable {
            Page::new(&self.arguments, contract.page.ok_or(Invalid)?, true)?;
        }
        if !scopes.contains(&self.records.grant()?) || !scopes.iter().any(|s| s == "fs:sql") {
            return Err(Denied);
        }
        if self.records.latest()?.shared_cases
            && !matches!(self.records.operation, Operation::Migrate { .. })
        {
            let case = self
                .arguments
                .get("case_id")
                .and_then(Value::as_str)
                .ok_or(Invalid)?;
            if !scopes.contains(&self.records.case_grant(case)?) {
                return Err(Denied);
            }
        }
        Ok(matches!(
            self.records.operation,
            Operation::Migrate { dry_run: true }
        ))
    }
    /// Caller supplies the authenticated identity and owns the database transaction.
    pub fn execute(
        &self,
        db: &mut impl Database,
        tenant: &str,
        actor: &str,
        scopes: &[String],
    ) -> Result<Value> {
        self.authorize(scopes)?;
        let p = &self.records;
        if let Operation::Migrate { dry_run } = p.operation {
            return p.migrate(db, dry_run);
        }
        let schema = p.latest()?;
        let prefix = p.prefix();
        let expected = hash(&schema)?;
        let rows = db.query(
            &format!("SELECT digest FROM {prefix}_schema WHERE version=$1"),
            &[json!(schema.version)],
        )?;
        if rows != vec![vec![json!(expected)]] {
            return Err(Incompatible);
        }
        let owner = if schema.shared_cases {
            self.arguments["case_id"].as_str().ok_or(Invalid)?
        } else {
            actor
        };
        let mut args = vec![json!(tenant), json!(owner)];
        let mut condition = "tenant=$1 AND principal=$2".to_string();
        let a = &self.arguments;
        let mutation = if let Operation::Transition { spec } = &p.operation {
            match spec.prepare(self, db, &args)? {
                transition::Prepared::Write(m) => Some(m),
                transition::Prepared::Complete(result) => return Ok(result),
            }
        } else {
            None
        };
        let writes = match (&p.operation, &mutation) {
            (Operation::Transaction { changes }, _) => Some((changes.as_slice(), a)),
            (_, Some(m)) => Some((std::slice::from_ref(&m.change), &m.arguments)),
            _ => None,
        };
        if let Some((changes, a)) = writes {
            if a["request_id"].as_str().is_none_or(|s| s.trim().is_empty()) {
                return Err(Invalid);
            }
            let pin = if mutation.is_some() {
                hash(&(actor, self, a))?
            } else if schema.shared_cases {
                hash(&(actor, self))?
            } else {
                hash(self)?
            };
            let mut receipt = args.clone();
            let events: Vec<_> = changes
                .iter()
                .map(|change| {
                    json!({
                        "entity":change.entity,"id":a[&change.id],"delete":change.delete,
                        "finalize":change.finalize,"previous":change.revision.as_ref().map(|r|&a[r])
                    })
                })
                .collect();
            let mut payload = json!({"schema":schema.version,"changes":events});
            if schema.shared_cases {
                payload["actor"] = json!(actor);
                payload["case_id"] = json!(owner);
            }
            receipt.extend([
                a["request_id"].clone(),
                json!(pin),
                json!(payload.to_string()),
            ]);
            let result=db.query(&format!("INSERT INTO {prefix}_outbox VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING RETURNING digest"),&receipt)?;
            if result.is_empty() {
                let prior = db.query(
                    &format!(
                        "SELECT digest FROM {prefix}_outbox WHERE {condition} AND request_id=$3"
                    ),
                    &receipt[..3],
                )?;
                if prior != vec![vec![json!(pin)]] {
                    return Err(Conflict);
                }
            } else {
                for c in changes {
                    let mut params = args.clone();
                    if a[&c.id].as_str().is_none_or(|s| s.trim().is_empty()) {
                        return Err(Invalid);
                    }
                    params.push(a[&c.id].clone());
                    let table = p.table(&c.entity);
                    let guard =
                        format!("{condition} AND c_id=$3 AND c_revision=$4 AND c_finalized=0");
                    if let Some(rev) = &c.revision {
                        params.push(a[rev].clone())
                    }
                    if let Some(source) = &c.when {
                        let entity = &schema.entities[&c.entity];
                        let mut vars = Vars::from([("record_id".into(), a[&c.id].clone())]);
                        if c.revision.is_some() {
                            // The mutation below repeats this tenant, owner, revision and
                            // finalization predicate. A concurrent change fails the write.
                            let cols = entity
                                .fields
                                .keys()
                                .map(|k| column(k))
                                .collect::<Vec<_>>()
                                .join(",");
                            let rows = db.query(
                                &format!("SELECT {cols} FROM {table} WHERE {guard}"),
                                &params,
                            )?;
                            let [row] = rows.as_slice() else {
                                return Err(Conflict);
                            };
                            if row.len() != entity.fields.len() {
                                return Err(Incompatible);
                            }
                            for ((field, ty), value) in entity.fields.iter().zip(row) {
                                vars.insert(format!("before_{field}"), decode(value, *ty)?);
                            }
                        }
                        for (field, argument) in &c.values {
                            vars.insert(format!("after_{field}"), a[argument].clone());
                        }
                        let bindings = rule(source);
                        let outcome = c
                            .predicate(entity, &bindings)?
                            .evaluate(&vars, &mut 1)
                            .map_err(|_| Invalid)?;
                        if outcome.get("valid") != Some(&Value::Bool(true)) {
                            return Err(Conflict);
                        }
                    }
                    if c.revision.is_none() {
                        db.query(
                            &format!("INSERT INTO {prefix}_ids VALUES($1,$2,$3,$4)"),
                            &[
                                json!(tenant),
                                json!(owner),
                                json!(c.entity),
                                a[&c.id].clone(),
                            ],
                        )?;
                    }
                    let sql = if c.delete {
                        format!("DELETE FROM {table} WHERE {guard} RETURNING c_id")
                    } else {
                        let values = crate::project(&c.values, a).ok_or(Invalid)?;
                        schema.entities[&c.entity].check_row(&values)?;
                        let mut names = Vec::new();
                        let mut slots = Vec::new();
                        for (k, v) in values {
                            names.push(column(&k));
                            params.push(bind(&v));
                            slots.push(format!("${}", params.len()));
                        }
                        let finalized = u8::from(c.finalize);
                        if c.revision.is_some() {
                            let assigns = names
                                .iter()
                                .zip(slots)
                                .map(|(k, v)| format!("{k}={v}"))
                                .collect::<Vec<_>>()
                                .join(",");
                            format!(
                                "UPDATE {table} SET {assigns},c_finalized={finalized},c_revision=c_revision+1 WHERE {guard} RETURNING c_id"
                            )
                        } else {
                            format!(
                                "INSERT INTO {table}(tenant,principal,c_id,c_revision,c_finalized,{}) VALUES($1,$2,$3,1,{finalized},{}) RETURNING c_id",
                                names.join(","),
                                slots.join(",")
                            )
                        }
                    };
                    if db.query(&sql, &params)?.len() != 1 {
                        return Err(Conflict);
                    }
                }
            }
            return Ok(mutation.map_or_else(|| json!({"committed":true}), |m| m.result));
        }
        if let Operation::List { filters, .. } | Operation::Report { filters, .. } = &p.operation {
            for (col, arg) in filters {
                args.push(bind(&a[arg]));
                condition.push_str(&format!(" AND {}=${}", column(col), args.len()));
            }
        }
        if let Operation::Report {
            entity,
            amount,
            group: Some(g),
            stable,
            ..
        } = &p.operation
        {
            let window = Page::new(a, g.size, *stable)?;
            let limit = window.limit(&mut args);
            // Unit and dimension are approved text columns. Count the groups in
            // the same snapshot as the page and never add unlike denominations.
            let keys = format!("{},{}", column(&g.unit), column(&g.by));
            let sql = format!(
                "SELECT {keys},COUNT(*),CAST(SUM({}) AS BIGINT),COUNT(*) OVER () FROM {} WHERE {condition} GROUP BY {keys} ORDER BY {keys} {limit}",
                column(amount),
                p.table(entity)
            );
            let rows = db.query(&sql, &args)?;
            let mut page = Vec::new();
            let visible = if window.stable {
                rows.len()
            } else {
                window.size
            };
            for row in rows.iter().take(visible) {
                let [unit, group, count, total, groups] = row.as_slice() else {
                    return Err(Incompatible);
                };
                page.push(json!({"unit":decode(unit,Ty::Text)?,"group":decode(group,Ty::Text)?,"count":decode(count,Ty::Integer)?,"total":decode(total,Ty::Integer)?,"groups":decode(groups,Ty::Integer)?}));
            }
            if !window.stable {
                return Ok(json!({"rows":page,"more":rows.len()>window.size}));
            }
            return window.response(self, tenant, actor, page);
        }
        if let Operation::Report { entity, amount, .. } = &p.operation {
            let rows = db.query(
                &format!(
                    "SELECT COUNT(*),CAST(COALESCE(SUM({}),0) AS BIGINT) FROM {} WHERE {condition}",
                    column(amount),
                    p.table(entity)
                ),
                &args,
            )?;
            return match rows.first().map(Vec::as_slice) {
                Some([count, total]) => Ok(json!({"count":count,"total":total})),
                _ => Err(Incompatible),
            };
        }
        let (entity, projection, suffix, window) = match &p.operation {
            Operation::Get {
                entity,
                projection,
                key_input,
            } => {
                args.push(a[key_input.as_deref().unwrap_or("id")].clone());
                (entity, projection, " AND c_id=$3".into(), None)
            }
            Operation::List {
                entity,
                projection,
                sort,
                descending,
                size,
                search,
                stable,
                ..
            } => {
                if let Some(key) = search {
                    args.push(a["search"].clone());
                    let func = if db.postgres() { "strpos" } else { "instr" };
                    condition.push_str(&format!(" AND {func}({},${})>0", column(key), args.len()));
                }
                let window = Page::new(a, *size, *stable)?;
                let limit = window.limit(&mut args);
                let tie = if sort == "id" { "" } else { ",c_id" };
                let dir = if *descending { "DESC" } else { "ASC" };
                (
                    entity,
                    projection,
                    format!(" ORDER BY {} {dir}{tie} {limit}", column(sort)),
                    Some(window),
                )
            }
            _ => return Err(Invalid),
        };
        let columns = projection
            .values()
            .map(|s| column(s))
            .collect::<Vec<_>>()
            .join(",");
        let rows = db.query(
            &format!(
                "SELECT {columns} FROM {} WHERE {condition}{suffix}",
                p.table(entity)
            ),
            &args,
        )?;
        let mut output = Vec::new();
        for row in rows {
            if row.len() != projection.len() {
                return Err(Incompatible);
            }
            let mut item = Vars::new();
            for ((alias, col), v) in projection.iter().zip(row) {
                item.insert(alias.clone(), decode(&v, schema.entities[entity].ty(col)?)?);
            }
            output.push(item);
        }
        if let Some(window) = window {
            window.response(self, tenant, actor, output)
        } else {
            match output.pop() {
                Some(row) => Ok(json!(row)),
                None if self.missing_as_null => Ok(Value::Null),
                None => Err(Conflict),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_pages_are_opt_in_and_reserve_their_controls() {
        let mut plan = json!({"namespace":"tasks","history":[{"version":1,"entities":{
            "work":{"fields":{"label":"text","weight":"integer"}}}}],
            "operation":{"op":"list","entity":"work","projection":{"name":"label"},
                "sort":"label","descending":false,"size":2}});
        let parse = |v: &Value| serde_json::from_value::<Plan>(v.clone()).unwrap();
        let old = parse(&plan);
        assert!(!old.contract().unwrap().inputs.contains_key("snapshot"));
        plan["operation"]["stable"] = json!(false);
        assert_eq!(old.grant(), parse(&plan).grant());
        assert!(
            serde_json::to_value(&old).unwrap()["operation"]
                .get("stable")
                .is_none()
        );
        plan["operation"]["stable"] = json!(true);
        assert_ne!(old.grant(), parse(&plan).grant());
        assert_eq!(
            parse(&plan).contract().unwrap().inputs["snapshot"],
            Ty::Text
        );
        for filters in [json!({"label":"snapshot"}), json!({"weight":"offset"})] {
            plan["operation"]["filters"] = filters;
            assert_eq!(parse(&plan).contract().unwrap_err(), Invalid);
        }
        plan["operation"] = json!({"op":"report","entity":"work","amount":"weight","stable":true});
        assert_eq!(parse(&plan).contract().unwrap_err(), Invalid);
    }

    #[test]
    fn stable_pages_bound_results_and_bind_the_partition() {
        let mut req: Request = serde_json::from_value(json!({"records":{"namespace":"tasks",
            "history":[{"version":1,"shared_cases":true,"entities":{"work":{"fields":{"label":"text"}}}}],
            "operation":{"op":"list","entity":"work","projection":{"name":"label"},
                "sort":"label","descending":false,"stable":true,"size":2}},
            "arguments":{"case_id":"one","offset":0,"snapshot":""}})).unwrap();
        let page = Page::new(&req.arguments, 2, true).unwrap();
        let select = |r: &Request, tenant: &str, count| {
            page.select(r, tenant, "actor", &mut vec![vec![json!("x")]; count])
        };
        assert_eq!(select(&req, "t", MAX_STABLE_ROWS + 1), Err(Limit));
        assert_eq!(
            page.response(&req, "t", "actor", vec![json!("x"); MAX_STABLE_ROWS + 1]),
            Ok(json!({"restart":"limit"}))
        );
        let result = select(&req, "t", MAX_STABLE_ROWS).unwrap();
        assert_eq!(result["total"], MAX_STABLE_ROWS);
        req.arguments
            .insert("snapshot".into(), result["snapshot"].clone());
        assert_eq!(select(&req, "t", MAX_STABLE_ROWS), Ok(result));
        assert_eq!(select(&req, "other", MAX_STABLE_ROWS), Err(Conflict));
        req.arguments.insert("case_id".into(), json!("two"));
        assert_eq!(select(&req, "t", MAX_STABLE_ROWS), Err(Conflict));
        req.arguments
            .insert("snapshot".into(), json!("A".repeat(64)));
        assert!(matches!(Page::new(&req.arguments, 2, true), Err(Invalid)));
    }

    #[test]
    fn grouped_reports_bind_unit_dimension_and_page_size() {
        let mut plan = json!({"namespace":"ledger","history":[{"version":1,"entities":{"entry":{"fields":{"currency":"text","category":"text","amount":"integer"}}}}],"operation":{"op":"report","entity":"entry","amount":"amount"}});
        let parse = |v: &Value| serde_json::from_value::<Plan>(v.clone()).unwrap();
        let original = parse(&plan);
        assert!(
            serde_json::to_value(&original).unwrap()["operation"]
                .get("group")
                .is_none()
        );
        plan["operation"]["group"] = json!({"unit":"currency","by":"category","size":8});
        let grouped = parse(&plan);
        assert_ne!(original.grant(), grouped.grant());
        assert_eq!(grouped.contract().unwrap().page, Some(8));
        for (key, value) in [
            ("by", json!("currency")),
            ("unit", json!("amount")),
            ("size", json!(9)),
            ("by", json!("category DESC")),
        ] {
            let mut invalid = plan.clone();
            invalid["operation"]["group"][key] = value;
            assert!(parse(&invalid).contract().is_err());
        }
    }

    #[test]
    fn conditional_keys_are_bound_and_cannot_be_weakened() {
        let base = json!({"version":1,"entities":{"item":{"fields":{"scope":"text","number":"integer","open":"boolean"}}}});
        let plan = |history: Value| {
            serde_json::from_value::<Plan>(json!({"namespace":"items","history":history,"operation":{"op":"migrate","dry_run":false}})).unwrap()
        };
        let old = plan(json!([base]));
        assert!(
            serde_json::to_value(&old).unwrap()["history"][0]["entities"]["item"]
                .get("unique_keys")
                .is_none()
        );
        let mut next = base.clone();
        next["version"] = json!(2);
        next["entities"]["item"]["unique_keys"] =
            json!({"live":{"columns":["number","scope"],"active":"open"}});
        let valid = plan(json!([base, next]));
        valid.contract().unwrap();
        let mut removed = base.clone();
        removed["version"] = json!(3);
        assert!(matches!(
            plan(json!([base, next, removed])).contract(),
            Err(Incompatible)
        ));
        for value in [
            json!({"columns":[]}),
            json!({"columns":["missing"]}),
            json!({"columns":["scope"],"active":"number"}),
            json!({"columns":["scope"],"active":"open OR true"}),
        ] {
            next["entities"]["item"]["unique_keys"]["live"] = value;
            assert!(plan(json!([base, next])).contract().is_err());
        }
    }

    #[test]
    fn transition_guards_are_typed_and_part_of_the_grant() {
        let mut spec = json!({
            "namespace":"prices",
            "history":[{"version":1,"entities":{"item":{"fields":{"price":"integer"}}}}],
            "operation":{"op":"transaction","changes":[{
                "entity":"item","id":"item_id","revision":"revision","values":{"price":"price"}
            }]}
        });
        let parse = |input: &Value| serde_json::from_value::<Plan>(input.clone()).unwrap();
        let original = parse(&spec);
        let before = original.grant().unwrap();
        assert!(
            serde_json::to_value(original).unwrap()["operation"]["changes"][0]
                .get("when")
                .is_none()
        );
        spec["operation"]["changes"][0]["when"] = json!("after_price >= before_price");
        let guarded = parse(&spec);
        guarded.contract().unwrap();
        assert_ne!(before, guarded.grant().unwrap());
        for invalid in ["before_price", "after_unknown > 1", "before_price == true"] {
            spec["operation"]["changes"][0]["when"] = json!(invalid);
            assert!(parse(&spec).contract().is_err());
        }
        spec["operation"]["changes"][0]["when"] = json!("before_price > 0");
        spec["operation"]["changes"][0]
            .as_object_mut()
            .unwrap()
            .remove("revision");
        assert!(parse(&spec).contract().is_err());
    }

    #[test]
    fn reject_breaking_or_unbound_definitions() {
        let original =
            json!({"version":1,"entities":{"item":{"fields":{"price":"integer","label":"text"}}}});
        let mut next = original.clone();
        next["version"] = json!(2);
        let plan = |history: Value| {
            serde_json::from_value::<Plan>(json!({"namespace":"price","history":history,"operation":{"op":"migrate","dry_run":false}})).unwrap()
        };
        let compatible = plan(json!([original, next]));
        assert!(compatible.contract().is_ok());
        for fields in [
            json!({"price":"integer"}),
            json!({"price":"text","label":"text"}),
            json!({"price":"integer","label":"text","bad-name":"text"}),
        ] {
            let mut bad = next.clone();
            bad["entities"]["item"]["fields"] = fields;
            assert!(plan(json!([original, bad])).contract().is_err());
        }
        let mut overwrite = next.clone();
        overwrite["backfill"] = json!({"item":{"price":"price"}});
        assert_eq!(
            plan(json!([original, overwrite])).contract().unwrap_err(),
            Incompatible
        );
        let mut cycle = next.clone();
        cycle["entities"]["item"]["references"] = json!({"label":"item"});
        assert!(plan(json!([original, cycle])).contract().is_err());
        let mut dry = serde_json::to_value(&compatible).unwrap();
        dry["operation"]["dry_run"] = json!(true);
        let grant = serde_json::from_value::<Plan>(dry)
            .unwrap()
            .grant()
            .unwrap();
        let req = Request {
            records: compatible,
            missing_as_null: false,
            arguments: Vars::new(),
        };
        assert_eq!(req.authorize(&["fs:sql".to_owned(), grant]), Err(Denied));
    }
}
