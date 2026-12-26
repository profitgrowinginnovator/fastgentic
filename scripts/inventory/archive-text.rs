//! Offline qualification only. No database, credential or network access.
mod archive_codec;
mod archive_map;
use archive_codec::{pack_text, restore_text};
use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::process::ExitCode;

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

fn convert(input: &[u8], mode: &str, field: &str) -> Option<Value> {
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

fn main() -> ExitCode {
    let mut bytes = Vec::new();
    let mut manifest = Vec::new();
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [mode, path, pin] = args.as_slice()
        && mode == "batch"
        && let Ok(file) = std::fs::File::open(path)
        && file.metadata().is_ok_and(|m| m.is_file())
        && file.take(262145).read_to_end(&mut manifest).is_ok()
        && io::stdin().take(4194305).read_to_end(&mut bytes).is_ok()
        && let Some(rows) = archive_map::batch(&bytes, &manifest, pin)
        && writeln!(io::stdout().lock(), "{rows}").is_ok()
    {
        return ExitCode::SUCCESS;
    }
    if let [mode, field] = args.as_slice()
        && io::stdin().take(65537).read_to_end(&mut bytes).is_ok()
        && let Some(row) = convert(&bytes, mode, field)
        && writeln!(io::stdout().lock(), "{row}").is_ok()
    {
        return ExitCode::SUCCESS;
    }
    eprintln!("invalid archive input or mapping; use pack|unpack FIELD or batch MANIFEST SHA256");
    ExitCode::FAILURE
}

#[test]
fn preserves_row_and_rejects_ambiguous_input() {
    let row = json!({"id":"one","notes":"雪".repeat(1200)});
    let packed = convert(&serde_json::to_vec(&row).unwrap(), "pack", "notes").unwrap();
    assert_eq!(
        convert(&serde_json::to_vec(&packed).unwrap(), "unpack", "notes"),
        Some(row)
    );
    for input in [
        r#"{"notes":"a","notes":"b"}"#,
        r#"{"part_0":"","notes":"a"}"#,
        r#"{"notes":4}"#,
        r#"{"notes":"a"}{}"#,
    ] {
        assert!(convert(input.as_bytes(), "pack", "notes").is_none());
    }
}
