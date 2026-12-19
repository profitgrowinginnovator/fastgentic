//! Fastgentic JSON v1: sorted keys, no whitespace, number lexemes preserved.
//! This is deliberately not advertised as RFC 8785/JCS float canonicalisation.
use crate::Error;
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor},
};
use serde_json::{Value, value::RawValue};
use std::{collections::BTreeMap, fmt};
struct Unique(BTreeMap<String, Box<RawValue>>);
impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Object;
        impl<'de> Visitor<'de> for Object {
            type Value = Unique;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("object with unique keys")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut result = BTreeMap::new();
                while let Some((key, value)) = map.next_entry::<String, Box<RawValue>>()? {
                    if result.insert(key, value).is_some() {
                        return Err(serde::de::Error::custom("duplicate key"));
                    }
                }
                Ok(Unique(result))
            }
        }
        d.deserialize_map(Object)
    }
}
pub fn parse(bytes: &[u8]) -> Result<Value, Error> {
    parse_bounded(bytes, 65_536)
}
pub fn parse_bounded(bytes: &[u8], limit: usize) -> Result<Value, Error> {
    parse_at(bytes, 0, limit)
}
fn parse_at(bytes: &[u8], depth: usize, limit: usize) -> Result<Value, Error> {
    if depth > 32 || bytes.len() > limit {
        return Err(Error::Invalid("JSON limit"));
    }
    let bytes = std::str::from_utf8(bytes)
        .map_err(|_| Error::Invalid("UTF-8"))?
        .trim();
    match bytes.as_bytes().first() {
        Some(b'{') => {
            let value: Unique = serde_json::from_str(bytes)?;
            let mut map = serde_json::Map::new();
            for (key, value) in value.0 {
                map.insert(key, parse_at(value.get().as_bytes(), depth + 1, limit)?);
            }
            Ok(Value::Object(map))
        }
        Some(b'[') => {
            let value: Vec<Box<RawValue>> = serde_json::from_str(bytes)?;
            Ok(Value::Array(
                value
                    .into_iter()
                    .map(|v| parse_at(v.get().as_bytes(), depth + 1, limit))
                    .collect::<Result<_, _>>()?,
            ))
        }
        _ => Ok(serde_json::from_str(bytes)?),
    }
}
pub fn canonical(value: &Value) -> Result<Vec<u8>, Error> {
    fn ordered(value: &Value) -> Value {
        match value {
            Value::Object(map) => Value::Object(
                map.iter()
                    .collect::<BTreeMap<_, _>>()
                    .into_iter()
                    .map(|(k, v)| (k.clone(), ordered(v)))
                    .collect(),
            ),
            Value::Array(values) => Value::Array(values.iter().map(ordered).collect()),
            other => other.clone(),
        }
    }
    Ok(serde_json::to_vec(&ordered(value))?)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserve_numbers_and_reject_ambiguity() {
        let v = parse(br#"{"z":184467440737095516161234567890,"a":1.2300e-40}"#).unwrap();
        assert_eq!(
            canonical(&v).unwrap(),
            br#"{"a":1.2300e-40,"z":184467440737095516161234567890}"#
        );
        assert!(parse(br#"{"a":1,"a":2}"#).is_err());
        assert!(parse(br#"{"a":{"x":1,"x":2}}"#).is_err());
    }
}
