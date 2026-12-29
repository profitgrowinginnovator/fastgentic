//! Signed text-state transitions. Evaluate against an owner-scoped snapshot,
//! then reuse the transaction writer's revision check, invariants and outbox.
use super::*;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Transition {
    entity: String,
    key: String,
    inputs: BTreeMap<String, [usize; 2]>,
    projection: Mapping,
    journal: String,
    branches: Vec<Branch>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Branch {
    create: bool,
    when: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    check: Option<Check>,
    // An absent event denotes a read-only replay with no assignments.
    event: Option<String>,
    #[serde(default)]
    constants: Mapping,
    #[serde(default)]
    copy: Mapping,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Check {
    Member {
        field: String,
        property: String,
        input: String,
    },
    PrefixedKey {
        input: String,
        prefix: String,
    },
}

impl Check {
    fn matches(&self, row: &Vars, args: &Vars, key: &Value) -> Result<bool> {
        match self {
            Self::Member {
                field,
                property,
                input,
            } => {
                let values: Vec<Value> =
                    serde_json::from_str(row[field].as_str().ok_or(Incompatible)?)
                        .map_err(|_| Incompatible)?;
                if values.len() > 100 {
                    return Err(Limit);
                }
                Ok(values.iter().any(|v| v.get(property) == Some(&args[input])))
            }
            Self::PrefixedKey { input, prefix } => {
                Ok(args[input].as_str().ok_or(Invalid)?.strip_prefix(prefix) == key.as_str())
            }
        }
    }
}

pub(super) enum Prepared {
    Write(Box<Mutation>),
    Complete(Value),
}

pub(super) struct Mutation {
    pub change: Change,
    pub arguments: Vars,
    pub result: Value,
}

impl Branch {
    fn guard<'a>(
        &self,
        spec: &Transition,
        e: &Entity,
        bindings: &'a rules::Bindings,
    ) -> Result<rules::Plan<'a>> {
        let mut fields = Fields::new();
        for key in spec.inputs.keys() {
            fields.insert(format!("arg_{key}"), Ty::Text);
        }
        if !self.create {
            for key in e.fields.keys() {
                fields.insert(format!("old_{key}"), Ty::Text);
            }
        }
        let known = fields.keys().cloned().collect();
        fields.insert("valid".into(), Ty::Boolean);
        rules::prepare(1, bindings, &fields, &known).map_err(|_| Invalid)
    }
}

impl Transition {
    pub(super) fn contract(
        &self,
        entities: &BTreeMap<String, Entity>,
        inputs: &mut Fields,
        outputs: &mut Fields,
    ) -> Result<()> {
        let e = entities.get(&self.entity).ok_or(Invalid)?;
        if !e.fields.contains_key(&self.journal)
            || e.fields.values().any(|ty| *ty != Ty::Text)
            || !self.inputs.contains_key(&self.key)
            || !(1..=16).contains(&self.branches.len())
            || !(1..=24).contains(&self.projection.len())
        {
            return Err(Invalid);
        }
        for (key, [min, max]) in &self.inputs {
            if min > max || *max > 512 {
                return Err(Invalid);
            }
            field(inputs, key, Ty::Text)?;
        }
        for (alias, col) in &self.projection {
            if col != "id" && !e.fields.contains_key(col) {
                return Err(Invalid);
            }
            field(outputs, alias, Ty::Text)?;
        }
        for b in &self.branches {
            b.guard(self, e, &rule(&b.when))?;
            match &b.check {
                Some(Check::Member {
                    field,
                    property,
                    input,
                }) if b.create
                    || !e.fields.contains_key(field)
                    || !name(property)
                    || !self.inputs.contains_key(input) =>
                {
                    return Err(Invalid);
                }
                Some(Check::PrefixedKey { input, prefix })
                    if !self.inputs.contains_key(input)
                        || prefix.len() > 128
                        || prefix.contains('\0') =>
                {
                    return Err(Invalid);
                }
                _ => {}
            }
            let mut assigned = BTreeSet::from([&self.journal]);
            for col in b.constants.keys().chain(b.copy.keys()) {
                if !e.fields.contains_key(col) || !assigned.insert(col) {
                    return Err(Invalid);
                }
            }
            if b.copy.values().any(|key| !self.inputs.contains_key(key))
                || b.constants
                    .values()
                    .any(|v| v.len() > 512 || v.contains('\0'))
                || b.create && assigned.len() != e.fields.len()
                || b.event
                    .as_ref()
                    .map_or(b.create || assigned.len() != 1, |s| {
                        s.is_empty() || s.len() > 128 || s.contains('\0')
                    })
            {
                return Err(Invalid);
            }
        }
        Ok(())
    }

    pub(super) fn prepare(
        &self,
        req: &Request,
        db: &mut impl Database,
        scope: &[Value],
    ) -> Result<Prepared> {
        let p = &req.records;
        let e = &p.latest()?.entities[&self.entity];
        let a = &req.arguments;
        for (key, [min, max]) in &self.inputs {
            if !(*min..=*max).contains(&a[key].as_str().ok_or(Invalid)?.chars().count()) {
                return Err(Invalid);
            }
        }
        let id = &a[&self.key];
        let cols = e
            .fields
            .keys()
            .map(|k| column(k))
            .collect::<Vec<_>>()
            .join(",");
        let rows = db.query(
            &format!(
                "SELECT c_revision,{cols} FROM {} WHERE tenant=$1 AND principal=$2 AND c_id=$3",
                p.table(&self.entity)
            ),
            &[scope[0].clone(), scope[1].clone(), id.clone()],
        )?;
        let mut row = Vars::new();
        let mut vars: Vars = a
            .iter()
            .map(|(k, v)| (format!("arg_{k}"), v.clone()))
            .collect();
        let revision = match rows.as_slice() {
            [] => None,
            [values] if values.len() == e.fields.len() + 1 => {
                for (key, v) in e.fields.keys().zip(&values[1..]) {
                    row.insert(key.clone(), decode(v, Ty::Text)?);
                    vars.insert(format!("old_{key}"), v.clone());
                }
                Some(decode(&values[0], Ty::Integer)?)
            }
            _ => return Err(Incompatible),
        };
        for b in &self.branches {
            if b.create != revision.is_none() {
                continue;
            }
            let bindings = rule(&b.when);
            if b.guard(self, e, &bindings)?
                .evaluate(&vars, &mut 1)
                .map_err(|_| Invalid)?
                .get("valid")
                != Some(&json!(true))
            {
                continue;
            }
            if let Some(check) = &b.check
                && !check.matches(&row, a, id)?
            {
                continue;
            }
            row.insert("id".into(), id.clone());
            let project = |r: &Vars| {
                crate::project(&self.projection, r)
                    .map(|v| json!(v))
                    .ok_or(Invalid)
            };
            let Some(event) = &b.event else {
                return Ok(Prepared::Complete(project(&row)?));
            };
            row.extend(crate::project(&b.copy, a).ok_or(Invalid)?);
            row.extend(b.constants.iter().map(|(k, v)| (k.clone(), json!(v))));
            let mut log: Vec<String> = if b.create {
                vec![]
            } else {
                serde_json::from_str(row[&self.journal].as_str().ok_or(Incompatible)?)
                    .map_err(|_| Incompatible)?
            };
            log.push(event.clone());
            let history = json!(serde_json::to_string(&log).map_err(|_| Invalid)?);
            if !Ty::Text.fits(&history) {
                return Err(Limit);
            }
            row.insert(self.journal.clone(), history);
            let result = project(&row)?;
            let values = e
                .fields
                .keys()
                .map(|k| (k.clone(), format!("value_{k}")))
                .collect();
            let mut arguments: Vars = row
                .into_iter()
                .map(|(k, v)| (format!("value_{k}"), v))
                .collect();
            arguments.insert("request_id".into(), json!(hash(&(req, &revision))?));
            let change = Change {
                entity: self.entity.clone(),
                id: "value_id".into(),
                revision: revision.map(|v| {
                    arguments.insert("previous".into(), v);
                    "previous".into()
                }),
                when: None,
                values,
                finalize: false,
                delete: false,
            };
            return Ok(Prepared::Write(Box::new(Mutation {
                change,
                arguments,
                result,
            })));
        }
        // No matching branch. Nothing was written, so the signed caller can
        // report a terminal conflict after receiving a durable receipt.
        Ok(Prepared::Complete(Value::Null))
    }
}
