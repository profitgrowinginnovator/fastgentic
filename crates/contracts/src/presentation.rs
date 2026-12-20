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

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ActionTextInput {
    pub name: String,
    pub label: String,
    pub max_length: usize,
}

/// A signed action that supplies an application-defined input to a durable wait.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventAction {
    pub label: String,
    pub actor: Option<String>,
    pub subscription: String,
    pub payload: Value,
    pub text_input: Option<ActionTextInput>,
    pub sandbox_document: Option<String>,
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
            && self.sandbox_document.as_ref().is_none_or(|document| {
                !document.trim().is_empty()
                    && document.len() <= 4096
                    && self
                        .text_input
                        .as_ref()
                        .is_some_and(|field| field.max_length >= 384)
            })
            && self.text_input.as_ref().is_none_or(|field| {
                safe_key(&field.name)
                    && self.payload.get(&field.name).is_none()
                    && !field.label.trim().is_empty()
                    && field.label.len() <= 120
                    && !field.label.chars().any(char::is_control)
                    && (1..=512).contains(&field.max_length)
            })
    }

    pub fn payload_with_text(self, text: Option<String>) -> Option<Value> {
        let mut payload = self.payload;
        match (self.text_input, text) {
            (None, None) => Some(payload),
            (Some(field), Some(text))
                if !text.trim().is_empty()
                    && text.len() <= field.max_length
                    && !text.chars().any(char::is_control) =>
            {
                payload
                    .as_object_mut()?
                    .insert(field.name, Value::String(text));
                Some(payload)
            }
            _ => None,
        }
    }
}

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct PresentationActionQuery {
    pub execution: String,
    pub reference: String,
    pub text: Option<String>,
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

    #[test]
    fn variable_text_cannot_replace_a_fixed_action_value() {
        let action = |name: &str| -> EventAction {
            serde_json::from_value(json!({
                "label": "Approve",
                "subscription": "approval",
                "payload": {"choice": "approve"},
                "text_input": {"name": name, "label": "Note", "max_length": 8},
            }))
            .unwrap()
        };
        assert!(!action("choice").valid());
        assert!(action("note").valid());
        assert!(action("note").payload_with_text(None).is_none());
        assert!(
            action("note")
                .payload_with_text(Some("界".repeat(3)))
                .is_none()
        );
        assert_eq!(
            action("note").payload_with_text(Some("Reviewed".into())),
            Some(json!({"choice": "approve", "note": "Reviewed"})),
        );
    }
}
