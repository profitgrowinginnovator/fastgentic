use serde_json::{Value, json};
// Qualification codec for a bounded, immutable record. Compare against the
// operator's original bytes too: the checksum alone cannot attest provenance.
fn archive_text(text: &str) -> Option<Value> {
    use sha2::{Digest, Sha256};
    if text.len() > 4096 || text.contains('\0') {
        return None;
    }
    let mut parts = json!({"text_sha256":hex::encode(Sha256::digest(text.as_bytes()))});
    let mut rest = text;
    // Each non-final fragment consumes at least 509 bytes, so nine suffice.
    for n in 0..9 {
        let (chunk, tail) = rest.split_at(rest.floor_char_boundary(512));
        parts[format!("part_{n}")] = json!(chunk);
        rest = tail;
    }
    if !rest.is_empty() {
        return None;
    }
    Some(parts)
}

pub fn pack_text(mut row: Value, field: &str) -> Option<Value> {
    let map = row.as_object_mut()?;
    if map
        .keys()
        .any(|k| k.starts_with("part_") || k == "text_sha256")
    {
        return None;
    }
    let value = map.remove(field)?;
    let parts = archive_text(value.as_str()?)?;
    map.extend(parts.as_object()?.clone());
    Some(row)
}

pub fn restore_text(mut row: Value, field: &str) -> Option<Value> {
    let map = row.as_object_mut()?;
    if map.contains_key(field) {
        return None;
    }
    let mut text = String::new();
    for n in 0..9 {
        let part = map.get(&format!("part_{n}")).and_then(Value::as_str)?;
        if part.len() > 512 {
            return None;
        }
        text.push_str(part);
    }
    // Require the canonical split, including empty trailing fragments.
    for (name, expected) in archive_text(&text)?.as_object().unwrap() {
        if map.remove(name).as_ref() != Some(expected) {
            return None;
        }
    }
    if map.keys().any(|key| key.starts_with("part_")) {
        return None;
    }
    map.insert(field.into(), json!(text));
    Some(row)
}

#[test]
fn bounded_text_round_trip_requires_all_ordered_parts() {
    let text = format!("{}🚄{}", "a".repeat(511), "z".repeat(3581));
    let parts = archive_text(&text).unwrap();
    assert_eq!(parts["part_0"].as_str().unwrap().len(), 511);
    assert_eq!(parts["part_8"], "z");
    assert_eq!(
        restore_text(parts.clone(), "notes").unwrap(),
        json!({"notes":text})
    );
    assert_eq!(archive_text(&(text + "x")), None);
    assert_eq!(archive_text("a\0b"), None);
    for field in ["part_0", "part_8", "text_sha256"] {
        let mut changed = parts.clone();
        changed[field] = json!("other");
        assert!(restore_text(changed, "notes").is_none());
    }
    let mut missing = archive_text("short").unwrap();
    missing.as_object_mut().unwrap().remove("part_8");
    assert!(restore_text(missing, "notes").is_none());
}
