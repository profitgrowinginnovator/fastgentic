use crate::*;
use serde::Deserialize;
use std::collections::BTreeMap;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Relation {
    pub field: String,
    pub entity: String,
    pub key: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entity {
    pub fields: Fields,
    pub key: String,
    pub relations: Vec<Relation>,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Read,
    Write,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Statement {
    pub id: String,
    pub entity: String,
    pub mode: Mode,
    /// Ordered (column name, input field) bindings match the named SQL statement.
    pub parameters: Vec<(String, String)>,
    pub columns: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sor {
    pub entities: BTreeMap<String, Entity>,
    pub inputs: Fields,
    pub output_types: Fields,
    pub outputs: BTreeMap<String, String>,
    pub schema_version: u32,
    pub statements: Vec<Statement>,
}
impl Sor {
    pub fn validate(&self) -> bool {
        if self.entities.is_empty()
            || self.entities.len() > 32
            || !valid_fields(&self.inputs)
            || !valid_fields(&self.output_types)
            || self.schema_version == 0
            || self.statements.is_empty()
            || self.statements.len() > 16
        {
            return false;
        }
        for (name, e) in &self.entities {
            if !identifier(name)
                || !valid_fields(&e.fields)
                || !e.fields.contains_key(&e.key)
                || e.fields.values().any(|v| *v == Ty::Integers)
            {
                return false;
            }
            for r in &e.relations {
                let Some(other) = self.entities.get(&r.entity) else {
                    return false;
                };
                if other.key != r.key
                    || !e.fields.contains_key(&r.field)
                    || e.fields.get(&r.field) != other.fields.get(&r.key)
                {
                    return false;
                }
            }
        }
        for s in &self.statements {
            let Some(e) = self.entities.get(&s.entity) else {
                return false;
            };
            if !identifier(&s.id)
                || s.parameters.len() > 32
                || s.columns.len() > 32
                || s.parameters.iter().any(|(col, input)| {
                    !e.fields.contains_key(col) || e.fields.get(col) != self.inputs.get(input)
                })
                || s.columns
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    != s.columns.len()
                || s.columns.iter().any(|c| !e.fields.contains_key(c))
            {
                return false;
            }
        }
        let last = self.statements.last().unwrap();
        let entity = &self.entities[&last.entity];
        last.columns
            .iter()
            .all(|col| self.outputs.values().any(|v| v == col))
            && self.outputs.len() == self.output_types.len()
            && self.outputs.iter().all(|(out, col)| {
                last.columns.contains(col) && self.output_types.get(out) == entity.fields.get(col)
            })
    }
}
