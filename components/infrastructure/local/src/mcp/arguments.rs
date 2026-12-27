// Sign fixed case/tenant values into the tool, while exposing only its declared input fields.
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Schema {
    #[serde(rename = "type")]
    kind: String,
    #[serde(rename = "additionalProperties")]
    extra: bool,
    properties: BTreeMap<String, Field>,
    #[serde(default)]
    required: Vec<String>,
}

#[derive(Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
enum Field {
    #[serde(rename = "string")]
    Text {
        #[serde(rename = "minLength")]
        min: usize,
        #[serde(rename = "maxLength")]
        max: usize,
        #[serde(default, rename = "const", deserialize_with = "literal")]
        constant: Option<String>,
    },
    #[serde(rename = "integer")]
    Integer { minimum: i64, maximum: i64 },
}

// Missing means unconstrained. Explicit null is invalid for a string field.
fn literal<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Option<String>, D::Error> {
    String::deserialize(de).map(Some)
}

impl Schema {
    pub(super) fn load(schema: &Value, fixed: &Value) -> Option<Self> {
        let s: Self = serde_json::from_value(schema.clone()).ok()?;
        let fixed = fixed.as_object()?;
        let required: BTreeSet<_> = s.required.iter().collect();
        (s.kind == "object"
            && !s.extra
            && s.properties.len() <= 16
            && required.len() == s.required.len()
            && required == s.properties.keys().collect()
            && s.properties.iter().all(|(key, field)| {
                !fixed.contains_key(key)
                    && match field {
                        Field::Text { min, max, constant } => {
                            min <= max
                                && *max <= 8192
                                && constant
                                    .as_ref()
                                    .is_none_or(|s| (*min..=*max).contains(&s.chars().count()))
                        }
                        Field::Integer { minimum, maximum } => minimum <= maximum,
                    }
            }))
        .then_some(s)
    }

    pub(super) fn bind(&self, fixed: &Value, args: &Map<String, Value>) -> Option<Value> {
        if args.len() != self.properties.len() {
            return None;
        }
        let mut input = fixed.as_object()?.clone();
        for (name, field) in &self.properties {
            let value = args.get(name)?;
            let valid = match field {
                Field::Text { min, max, constant } => {
                    let text = value.as_str()?;
                    (*min..=*max).contains(&text.chars().count())
                        && constant.as_deref().is_none_or(|expected| text == expected)
                }
                Field::Integer { minimum, maximum } => {
                    (*minimum..=*maximum).contains(&value.as_i64()?)
                }
            };
            if !valid {
                return None;
            }
            input.insert(name.clone(), value.clone());
        }
        Some(Value::Object(input))
    }
}
