use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
pub type Vars = BTreeMap<String, Value>;
pub type Fields = BTreeMap<String, Ty>;
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ty {
    Text,
    Integer,
    Boolean,
    Integers,
}
impl Ty {
    pub fn fits(self, v: &Value) -> bool {
        match self {
            Self::Text => v.as_str().is_some_and(|s| s.len() <= 4096),
            Self::Integer => v.as_i64().is_some(),
            Self::Boolean => v.is_boolean(),
            Self::Integers => v
                .as_array()
                .is_some_and(|a| a.len() <= 128 && a.iter().all(|v| v.as_i64().is_some())),
        }
    }
}
pub fn identifier(s: &str) -> bool {
    !s.is_empty() && s.len() <= 80 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
pub fn valid_fields(fields: &Fields) -> bool {
    fields.len() <= 64 && fields.keys().all(|s| identifier(s))
}
pub fn check(fields: &Fields, values: &Vars) -> bool {
    fields.len() == values.len()
        && fields
            .iter()
            .all(|(key, ty)| values.get(key).is_some_and(|v| ty.fits(v)))
}
pub fn project(mapping: &BTreeMap<String, String>, values: &Vars) -> Option<Vars> {
    mapping
        .iter()
        .map(|(out, key)| Some((out.clone(), values.get(key)?.clone())))
        .collect()
}
