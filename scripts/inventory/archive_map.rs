// The expected digest comes from the operator's separately approved manifest.
// No tenant or actor is inferred from the exported record.
use super::archive_codec::{pack_text, restore_text};
use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::io::Read;

struct Row;
impl<'de> Visitor<'de> for Row {
    type Value = Value;
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a flat record with distinct text fields")
    }
    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Value, M::Error> {
        let mut row = serde_json::Map::new();
        while let Some((key, value)) = map.next_entry::<String, String>()? {
            if row.insert(key, json!(value)).is_some() {
                return Err(serde::de::Error::custom("duplicate field"));
            }
        }
        Ok(Value::Object(row))
    }
}

pub(super) fn convert(input: &[u8], mode: &str, field: &str) -> Option<Value> {
    if input.len() > 65536
        || field.is_empty()
        || field.len() > 64
        || field.contains('\0')
        || field.starts_with("part_")
        || field == "text_sha256"
    {
        return None;
    }
    let mut de = serde_json::Deserializer::from_slice(input);
    let row = de.deserialize_map(Row).ok()?;
    de.end().ok()?;
    if row.as_object()?.iter().any(|(key, v)| {
        key.is_empty()
            || key.len() > 64
            || key.contains('\0')
            || (key != field && v.as_str().is_none_or(|v| v.len() > 512 || v.contains('\0')))
    }) {
        return None;
    }
    let result = match mode {
        "pack" => pack_text(row, field),
        "unpack" => restore_text(row, field),
        _ => None,
    }?;
    (result.to_string().len() < 65536).then_some(result)
}

// Compare a complete, canonical provider readback to a separately pinned
// export. Never deserialize untrusted envelopes with last-key-wins semantics.
pub(super) fn verify_batch(
    input: &[u8],
    manifest: &[u8],
    pin: &str,
    mut readback: impl Read,
) -> Option<usize> {
    let expected = batch(input, manifest, pin)?;
    let count = expected.as_array()?.len();
    let mut canonical = serde_json::to_vec(&expected).ok()?;
    canonical.push(b'\n');
    // Read at most one excess byte, including for a corrupt or oversized file.
    let mut actual = Vec::new();
    (&mut readback)
        .take(canonical.len() as u64 + 1)
        .read_to_end(&mut actual)
        .ok()?;
    (actual == canonical).then_some(count)
}

fn digest(b: &[u8]) -> String {
    hex::encode(Sha256::digest(b))
}

pub(super) fn batch(input: &[u8], manifest: &[u8], expected: &str) -> Option<Value> {
    if input.len() > 4_194_304 || manifest.len() > 262_144 || digest(manifest) != expected {
        return None;
    }
    let mut rows = std::str::from_utf8(input).ok()?.lines();
    let mut seen = BTreeSet::new();
    let mut results = Vec::new();
    let mut fields = None;
    for line in std::str::from_utf8(manifest).ok()?.lines() {
        if results.len() >= 512 || line.len() > 2048 {
            return None;
        }
        let mut de = serde_json::Deserializer::from_str(line);
        let m = de.deserialize_map(Row).ok()?;
        de.end().ok()?;
        if m.as_object()?.len() != 6 {
            return None;
        }
        let get = |k: &str| {
            m.get(k)?.as_str().filter(|v| {
                !v.is_empty()
                    && v.len() <= 256
                    && v.trim() == *v
                    && !v.chars().any(char::is_control)
            })
        };
        let (id, tenant, owner, key, field) = (
            get("id")?,
            get("tenant")?,
            get("owner")?,
            get("key")?,
            get("field")?,
        );
        let schema = (key.to_owned(), field.to_owned());
        if fields.get_or_insert(schema.clone()) != &schema
            || key.starts_with("part_")
            || key == "text_sha256"
            || key == field
            || !seen.insert(id.to_owned())
        {
            return None;
        }
        let raw = rows.next()?.as_bytes();
        if digest(raw) != get("sha256")? {
            return None;
        }
        let record = convert(raw, "pack", field)?;
        if record.get(key)?.as_str()? != id {
            return None;
        }
        results.push(json!({"tenant":tenant,"owner":owner,"record":record}));
    }
    (!results.is_empty() && rows.next().is_none()).then_some(Value::Array(results))
}

#[test]
fn complete_ordered_snapshot_only() {
    let a = r#"{"case_id":"a","history":"[]"}"#;
    let b = r#"{"case_id":"b","history":"[1]"}"#;
    let entry = |id: &str, row: &str| {
        json!({"id":id,"owner":"sam","tenant":"example","key":"case_id","field":"history","sha256":digest(row.as_bytes())}).to_string()
    };
    let ma = entry("a", a);
    let mb = entry("b", b);
    let m = format!("{ma}\n{mb}");
    let input = format!("{a}\n{b}\n");
    let pin = digest(m.as_bytes());
    let run = |s: &str, m: &str| batch(s.as_bytes(), m.as_bytes(), &pin);
    let result = run(&input, &m).unwrap();
    assert_eq!(result[1]["owner"], "sam");
    assert_eq!(result[1]["record"]["case_id"], "b");
    for changed in [
        a.to_string(),
        format!("{b}\n{a}"),
        format!("{input}{a}"),
        input.replace("[1]", "[2]"),
    ] {
        assert!(run(&changed, &m).is_none());
    }
    assert!(run(&input, &m.replace("sam", "alex")).is_none());
    for invalid in [format!("{ma}\n{ma}"), entry("b", a), ma.replace("sam", " ")] {
        let rows = if invalid.contains('\n') {
            format!("{a}\n{a}")
        } else {
            a.to_string()
        };
        assert!(
            batch(
                rows.as_bytes(),
                invalid.as_bytes(),
                &digest(invalid.as_bytes())
            )
            .is_none()
        );
    }
}

#[test]
fn generated_fields_are_never_source_identifiers() {
    let row = br#"{"history":"abc"}"#;
    for (key, id) in [
        ("part_0", "abc".to_owned()),
        ("text_sha256", digest(b"abc")),
    ] {
        let manifest=json!({"key":key,"id":id,"field":"history","tenant":"example","owner":"sam","sha256":digest(row)}).to_string();
        let bytes = manifest.as_bytes();
        assert!(batch(row, bytes, &digest(bytes)).is_none());
    }
}
