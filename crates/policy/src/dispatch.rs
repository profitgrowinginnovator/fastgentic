//! Match the exact dispatch preimage already checked by the kernel.
//! Constants are canonical JSON text, so reparsing cannot hide duplicate keys.
use super::{digest, hash, valid};
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Dispatch {
    effect: String,
    contract: String,
    target_sha256: String,
    constants_json: String,
    field: String,
    prefix: String,
    suffix: String,
}

fn bounded(value: &Value, depth: usize) -> bool {
    depth <= 12
        && match value {
            Value::Number(n) => n.is_i64() || n.is_u64(),
            Value::Array(a) => a.iter().all(|v| bounded(v, depth + 1)),
            Value::Object(o) => o.values().all(|v| bounded(v, depth + 1)),
            _ => true,
        }
}

pub(super) fn required<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Dispatch>, D::Error> {
    let binding = Dispatch::deserialize(d)?;
    if !valid(&binding.effect)
        || !valid(&binding.contract)
        || !valid(&binding.field)
        || !hash(&binding.target_sha256)
        || binding.constants_json.len() > 32768
        || binding.prefix.len() + binding.suffix.len() > 8192
        || binding.constants().is_none()
    {
        return Err(serde::de::Error::custom("invalid dispatch binding"));
    }
    Ok(Some(binding))
}

impl Dispatch {
    fn constants(&self) -> Option<Value> {
        let mut value: Value = serde_json::from_str(&self.constants_json).ok()?;
        if value.as_object()?.contains_key(&self.field) || !bounded(&value, 0) {
            return None;
        }
        value.sort_all_objects();
        (serde_json::to_vec(&value).ok()? == self.constants_json.as_bytes()).then_some(value)
    }

    pub(super) fn input_digest(&self, data: &[u8]) -> Option<String> {
        let text = std::str::from_utf8(data).ok()?;
        if text.trim().is_empty() || text.len() > 32768 {
            return None;
        }
        let mut value = self.constants()?;
        value[&self.field] = Value::String(format!("{}{}{}", self.prefix, text, self.suffix));
        value.sort_all_objects();
        let input = serde_json::to_vec(&value).ok()?;
        let binding = serde_json::to_vec(&(
            &self.effect,
            &self.contract,
            &self.target_sha256,
            digest(&input),
        ))
        .ok()?;
        Some(digest(&binding))
    }
}
