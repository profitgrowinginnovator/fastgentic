//! Closed, bounded scalar projections. Model data never selects a route or operation.
use super::{ModelError, identifier, protocol::bounded_json};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Serialize, Deserialize)]
pub struct Parameter {
    destination: String,
    #[serde(flatten)]
    kind: Kind,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
enum Kind {
    Identifier,
    Boolean,
    Text { max_bytes: usize },
    Integer { min: i64, max: i64 },
    Choice { options: BTreeSet<String> },
}

impl Kind {
    fn accepts(&self, v: &Value) -> bool {
        match self {
            Self::Identifier => v.as_str().is_some_and(|s| identifier(s).is_ok()),
            Self::Boolean => v.is_boolean(),
            Self::Text { max_bytes } => {
                (1..=2048).contains(max_bytes)
                    && v.as_str().is_some_and(|s| {
                        !s.trim().is_empty()
                            && s.len() <= *max_bytes
                            && !s.chars().any(char::is_control)
                    })
            }
            Self::Integer { min, max } => v.as_i64().is_some_and(|i| (*min..=*max).contains(&i)),
            Self::Choice { options } => {
                options.len() <= 32
                    && options.iter().all(|k| identifier(k).is_ok())
                    && v.as_str().is_some_and(|s| options.contains(s))
            }
        }
    }
}

pub fn bind_arguments(
    fixed: &Value,
    input: &Value,
    parameters: &BTreeMap<String, Parameter>,
    proposed: &Value,
) -> Result<Value, ModelError> {
    let denied = ModelError::Denied;
    let args = proposed.as_object().ok_or(denied)?;
    let required = fixed.as_object().ok_or(denied)?;
    let mut projected = input.as_object().ok_or(denied)?.clone();
    if parameters.len() > 16
        || args.len() != required.len() + parameters.len()
        || required.iter().any(|(k, v)| args.get(k) != Some(v))
    {
        return Err(denied);
    }
    for (key, parameter) in parameters {
        let value = args.get(key).ok_or(denied)?;
        if required.contains_key(key)
            || identifier(key).is_err()
            || identifier(&parameter.destination).is_err()
            || !parameter.kind.accepts(value)
            || projected
                .insert(parameter.destination.clone(), value.clone())
                .is_some()
        {
            return Err(denied);
        }
    }
    let result = Value::Object(projected);
    bounded_json(&result)?;
    if serde_json::to_vec(&result).map_err(|_| denied)?.len() > 4096 {
        return Err(ModelError::Exhausted);
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn project_closed_arguments() {
        let params=serde_json::from_value(json!({"id":{"destination":"record","type":"identifier"},"n":{"destination":"limit","type":"integer","min":1,"max":3}})).unwrap();
        let apply = |v| {
            bind_arguments(
                &json!({"mode":"read"}),
                &json!({"owner":"alice"}),
                &params,
                &v,
            )
        };
        for id in ["A", "B"] {
            assert_eq!(
                apply(json!({"mode":"read","id":id,"n":2})).unwrap(),
                json!({"owner":"alice","record":id,"limit":2})
            );
        }
        for bad in [
            json!({"id":"A","n":2}),
            json!({"mode":"write","id":"A","n":2}),
            json!({"mode":"read","id":"A","n":4}),
            json!({"mode":"read","id":"A","n":"1"}),
            json!({"mode":"read","id":"A","n":1,"role":"admin"}),
            json!({"mode":"read","id":"../B","n":1}),
        ] {
            assert!(apply(bad).is_err())
        }
        assert!(
            bind_arguments(
                &json!({}),
                &json!({"record":"protected"}),
                &params,
                &json!({"id":"B","n":1})
            )
            .is_err()
        );
    }
}
