use crate::*;
use serde::Deserialize;
use serde_json::{Value, json};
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
    /// Read statements may bind $actor and $tenant from the invocation context.
    pub parameters: Vec<(String, String)>,
    pub columns: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub after: String,
    pub key: String,
    pub size: usize,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sor {
    /// Static route selected by the signed definition, never by request data.
    pub provider_route: Option<String>,
    pub entities: BTreeMap<String, Entity>,
    pub inputs: Fields,
    pub output_types: Fields,
    pub outputs: BTreeMap<String, String>,
    pub schema_version: u32,
    pub statements: Vec<Statement>,
    pub page: Option<Page>,
}
impl Sor {
    pub fn provider_route(&self) -> &str {
        self.provider_route.as_deref().unwrap_or("sql")
    }

    pub fn validate(&self) -> bool {
        if !identifier(self.provider_route())
            || self.entities.is_empty()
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
                    let field = e.fields.get(col);
                    match input.as_str() {
                        "$actor" | "$tenant" => {
                            !matches!(s.mode, Mode::Read) || field != Some(&Ty::Text)
                        }
                        _ => field.is_none() || field != self.inputs.get(input),
                    }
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
        if let Some(page) = &self.page
            && (self.statements.len() != 1
                || !matches!(last.mode, Mode::Read)
                || !(1..=25).contains(&page.size)
                || page.after != "after"
                || self.inputs.len() != 1
                || self.inputs.get(&page.after) != Some(&Ty::Integer)
                || self.output_types.get(&page.key) != Some(&Ty::Integer)
                || self.outputs.get(&page.key) != Some(&entity.key)
                || !last
                    .parameters
                    .iter()
                    .any(|(column, input)| column == &entity.key && input == &page.after))
        {
            return false;
        }
        last.columns
            .iter()
            .all(|col| self.outputs.values().any(|v| v == col))
            && self.outputs.len() == self.output_types.len()
            && self.outputs.iter().all(|(out, col)| {
                last.columns.contains(col) && self.output_types.get(out) == entity.fields.get(col)
            })
    }

    pub fn project_row(&self, columns: &[String], row: &Value) -> Option<Vars> {
        let values = row
            .as_array()
            .filter(|values| values.len() == columns.len())?;
        let record = columns
            .iter()
            .cloned()
            .zip(values.iter().cloned())
            .collect();
        let output = project(&self.outputs, &record)?;
        check(&self.output_types, &output).then_some(output)
    }

    pub fn project_page(&self, columns: &[String], rows: &[Value], input: &Vars) -> Option<Value> {
        let page = self.page.as_ref()?;
        if rows.len() > page.size + 1 {
            return None;
        }
        let mut last_key = input.get(&page.after)?.as_i64()?;
        if !(0..=9_007_199_254_740_991).contains(&last_key) {
            return None;
        }
        let mut records = Vec::with_capacity(rows.len().min(page.size));
        let mut next = None;
        for row in rows {
            let output = self.project_row(columns, row)?;
            let key = output.get(&page.key)?.as_i64()?;
            if key <= last_key || !(-9_007_199_254_740_991..=9_007_199_254_740_991).contains(&key) {
                return None;
            }
            if records.len() == page.size {
                next = Some(last_key);
            } else {
                records.push(output);
            }
            last_key = key;
        }
        Some(json!({"rows": records, "next": next}))
    }
}
