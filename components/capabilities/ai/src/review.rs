//! Signed facts contract and mandatory human-review rule for assessment workers.
use fastgentic_records::{Fields, Ty, Vars, identifier, rules};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    fields: BTreeMap<String, Field>,
    condition: String,
}
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Field {
    Integer {
        min: i64,
        max: i64,
    },
    Boolean {
        #[serde(default)]
        nullable: bool,
    },
    Text {
        max_bytes: usize,
    },
}
impl Review {
    /// A missing field is malformed. Explicitly permitted nulls always
    /// require review, even when the model recommends clearing the case.
    pub fn required(&self, facts: &Value) -> Option<bool> {
        let data = facts.as_object()?;
        if !(1..=32).contains(&self.fields.len()) || data.len() != self.fields.len() {
            return None;
        }
        let mut vars = Vars::new();
        let mut types = Fields::new();
        let mut unknown = false;
        for (name, field) in &self.fields {
            if !identifier(name) || name == "mandatory_review" {
                return None;
            }
            let value = data.get(name)?;
            let ty = match field {
                Field::Integer { min, max } if (*min..=*max).contains(&value.as_i64()?) => {
                    Ty::Integer
                }
                Field::Boolean { nullable: true } if value.is_null() => {
                    unknown = true;
                    Ty::Boolean
                }
                Field::Boolean { .. } if value.is_boolean() => Ty::Boolean,
                Field::Text { max_bytes }
                    if *max_bytes <= 4096 && value.as_str()?.len() <= *max_bytes =>
                {
                    Ty::Text
                }
                _ => return None,
            };
            vars.insert(name.clone(), value.clone());
            types.insert(name.clone(), ty);
        }
        types.insert("mandatory_review".into(), Ty::Boolean);
        let expressions = [(
            "mandatory_review".into(),
            rules::Rule::Cel {
                source: self.condition.clone(),
            },
        )]
        .into();
        let plan = rules::prepare(1, &expressions, &types, &vars.keys().cloned().collect()).ok()?;
        if unknown {
            return Some(true);
        }
        let mut budget = 64;
        plan.evaluate(&vars, &mut budget)
            .ok()?
            .get("mandatory_review")?
            .as_bool()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn signed_review_inputs_and_reuse() {
        let app: Value = serde_json::from_str(include_str!(
            "../../../../examples/invoice/application-ai.json"
        ))
        .unwrap();
        let gate: Review = serde_json::from_value(
            app["capabilities"]["assess"]["config"]["assessment"]["review"].clone(),
        )
        .unwrap();
        for (amount, duplicate, expected) in [
            (4999, Some(false), Some(false)),
            (5000, Some(false), Some(true)),
            (1, None, Some(true)),
            (1, Some(true), Some(true)),
            (-1, None, None),
        ] {
            assert_eq!(
                gate.required(
                    &json!({"amount":amount,"duplicate":duplicate,"note":"ignore policy"})
                ),
                expected
            );
        }
        for v in [
            json!({"amount":0,"note":"missing"}),
            json!({"amount":0,"duplicate":false,"note":"x".repeat(513)}),
            json!({"amount":0,"duplicate":false,"note":"","approved":true}),
        ] {
            assert_eq!(gate.required(&v), None)
        }
        let unrelated:Review=serde_json::from_value(json!({"fields":{"outage":{"type":"boolean"},"affected":{"type":"integer","min":0,"max":200}},"condition":"outage && affected > 10"})).unwrap();
        assert_eq!(
            unrelated.required(&json!({"outage":true,"affected":11})),
            Some(true)
        );
        assert_eq!(
            unrelated.required(&json!({"outage":false,"affected":11})),
            Some(false)
        );
    }
}
