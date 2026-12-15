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
                safe_key(element) && spec["elements"][*element]["type"] == "Answer"
            }
            ["", "elements", element, "props", "rows", row, "value"] => {
                safe_key(element)
                    && row
                        .parse::<usize>()
                        .is_ok_and(|index| index < 32 && &index.to_string() == row)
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
        (value.len() <= 2000).then_some(TextPatch {
            op: "replace",
            path: &self.target,
            value,
        })
    }
}

fn safe_key(key: &str) -> bool {
    (1..=64).contains(&key.len())
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
        && !matches!(key, "__proto__" | "constructor" | "prototype")
}
