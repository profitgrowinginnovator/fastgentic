//! Text bindings for signed JSON-render views.
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextBinding {
    pub target: String,
    pub output: String,
}

#[derive(Serialize)]
pub struct TextPatch<'a> {
    pub op: &'static str,
    pub path: &'a str,
    pub value: &'a str,
}

impl TextBinding {
    pub fn valid_for(&self, spec: &Value) -> bool {
        let segments: Vec<_> = self.target.split('/').collect();
        let target = match segments.as_slice() {
            ["", "elements", element, "props", "text"] => {
                safe_key(element)
                    && matches!(
                        spec["elements"][*element]["type"].as_str(),
                        Some("Answer" | "Heading")
                    )
            }
            [
                "",
                "elements",
                element,
                "props",
                "rows",
                row,
                "cells",
                column,
            ] => {
                safe_key(element)
                    && bounded_index(row, 100)
                    && bounded_index(column, 16)
                    && spec["elements"][*element]["type"] == "RecordTable"
            }
            ["", "elements", element, "props", "rows", row, "value"] => {
                safe_key(element)
                    && bounded_index(row, 32)
                    && spec["elements"][*element]["type"] == "RecordDetail"
            }
            _ => false,
        };
        target && safe_key(&self.output) && spec.pointer(&self.target).is_some_and(Value::is_string)
    }

    pub fn project<'a>(&'a self, spec: &Value, output: &'a Value) -> Option<TextPatch<'a>> {
        if !self.valid_for(spec) {
            return None;
        }
        let value = output.get(&self.output)?.as_str()?;
        let element = self.target.split('/').nth(2)?;
        let heading = spec["elements"][element]["type"] == "Heading";
        let valid = value.len() <= 2000 && (!heading || (1..=120).contains(&value.chars().count()));
        valid.then_some(TextPatch {
            op: "replace",
            path: &self.target,
            value,
        })
    }
}

fn bounded_index(value: &str, upper: usize) -> bool {
    value
        .parse::<usize>()
        .is_ok_and(|index| index < upper && index.to_string() == value)
}

fn safe_key(key: &str) -> bool {
    (1..=64).contains(&key.len())
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
        && !matches!(key, "__proto__" | "constructor" | "prototype")
}

/// A signed action that supplies an application-defined input to a durable wait.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventAction {
    pub label: String,
    pub actor: Option<String>,
    pub subscription: String,
    pub payload: Value,
}

impl EventAction {
    pub fn valid(&self) -> bool {
        !self.label.trim().is_empty()
            && self.label.len() <= 120
            && !self.label.chars().any(char::is_control)
            && self.actor.as_deref().is_none_or(safe_key)
            && safe_key(&self.subscription)
            && !matches!(self.subscription.as_str(), "effects" | "retry")
            && self.payload.is_object()
            && self.payload.to_string().len() <= 2000
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresentationActionQuery {
    pub execution: String,
    pub reference: String,
}

impl PresentationActionQuery {
    pub fn valid(&self) -> bool {
        crate::execution_state::valid_execution_id(&self.execution)
            && self.reference.len() == 64
            && self
                .reference
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    }
}

/// Optional public metadata chosen by the signed presentation.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObservationBindings {
    #[serde(default)]
    pub citations: Vec<ObservationBinding>,
    #[serde(default)]
    pub notifications: Vec<ObservationBinding>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObservationBinding {
    pub field: String,
    pub label: String,
}

#[derive(Serialize)]
pub struct ObservationItem<'a> {
    pub reference: &'a str,
    pub label: &'a str,
}

impl ObservationBindings {
    pub fn valid(&self) -> bool {
        [self.citations.as_slice(), self.notifications.as_slice()]
            .into_iter()
            .all(|bindings| {
                let mut fields = std::collections::BTreeSet::new();
                bindings.len() <= 8
                    && bindings.iter().all(|binding| {
                        safe_key(&binding.field)
                            && fields.insert(&binding.field)
                            && !binding.label.trim().is_empty()
                            && binding.label.len() <= 120
                            && !binding.label.chars().any(char::is_control)
                    })
            })
    }

    pub fn project<'a>(
        bindings: &'a [ObservationBinding],
        output: &'a Value,
    ) -> Vec<ObservationItem<'a>> {
        bindings
            .iter()
            .filter_map(|binding| {
                let reference = output.get(&binding.field)?.as_str()?;
                safe_key(reference).then_some(ObservationItem {
                    reference,
                    label: &binding.label,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn signed_heading_projection_keeps_the_original_for_invalid_output() {
        let spec = json!({"elements":{"heading":{"type":"Heading","props":{"text":"Original"}}}});
        let binding = TextBinding {
            target: "/elements/heading/props/text".into(),
            output: "title".into(),
        };
        assert!(binding.project(&spec, &json!({"title":""})).is_none());
        assert!(
            binding
                .project(&spec, &json!({"title":"𠮷".repeat(121)}))
                .is_none()
        );
        assert!(
            binding
                .project(&spec, &json!({"title":"𠮷".repeat(120)}))
                .is_some()
        );
    }
}
