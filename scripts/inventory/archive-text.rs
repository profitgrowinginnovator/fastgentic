//! Offline qualification only. No database, credential or network access.
mod archive_codec;
mod archive_map;
use archive_map::{convert, verify_batch};
use serde_json::json;
use std::io::{self, Read, Write};
use std::process::ExitCode;

fn regular_file(path: &str) -> Option<std::fs::File> {
    // Reject FIFOs before open as well as non-files after open.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    file.metadata().ok()?.is_file().then_some(file)
}

fn main() -> ExitCode {
    let mut bytes = Vec::new();
    let mut manifest = Vec::new();
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [mode, path, pin, extra @ ..] = args.as_slice()
        && matches!((mode.as_str(), extra), ("batch", []) | ("verify", [_]))
        && let Some(file) = regular_file(path)
        && file.take(262145).read_to_end(&mut manifest).is_ok()
        && io::stdin().take(4194305).read_to_end(&mut bytes).is_ok()
    {
        if let [readback] = extra {
            if let Some(file) = regular_file(readback)
                && let Some(count) = verify_batch(&bytes, &manifest, pin, file)
                && writeln!(io::stdout().lock(), "{}", json!({"verified":count})).is_ok()
            {
                return ExitCode::SUCCESS;
            }
        } else if let Some(rows) = archive_map::batch(&bytes, &manifest, pin)
            && writeln!(io::stdout().lock(), "{rows}").is_ok()
        {
            return ExitCode::SUCCESS;
        }
    }
    if let [mode, field] = args.as_slice()
        && io::stdin().take(65537).read_to_end(&mut bytes).is_ok()
        && let Some(row) = convert(&bytes, mode, field)
        && writeln!(io::stdout().lock(), "{row}").is_ok()
    {
        return ExitCode::SUCCESS;
    }
    eprintln!(
        "invalid archive input or mapping; use pack|unpack FIELD or batch MANIFEST SHA256 or verify MANIFEST SHA256 READBACK"
    );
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

#[test]
fn readback_binds_every_assignment_and_history_byte() {
    use sha2::{Digest, Sha256};
    for (key, field) in [("case_id", "history"), ("matter", "audit")] {
        let row = json!({(key):"A",(field):format!("{}🦀", "x".repeat(511)), "status":"waiting"})
            .to_string();
        let manifest=json!({"key":key,"field":field,"id":"A","tenant":"T1","owner":"P1","sha256":hex::encode(Sha256::digest(row.as_bytes()))}).to_string();
        let pin = hex::encode(Sha256::digest(manifest.as_bytes()));
        let check = |data: &[u8]| verify_batch(row.as_bytes(), manifest.as_bytes(), &pin, data);
        let packed = archive_map::batch(row.as_bytes(), manifest.as_bytes(), &pin).unwrap();
        let full = format!("{packed}\n");
        assert_eq!(check(full.as_bytes()), Some(1));
        for change in [
            full.replace("T1", "T2"),
            full.replace("P1", "P2"),
            full.replace("waiting", "approved"),
            full.replace("🦀", "x"),
            full.replace("\"owner\":", "\"owner\":\"other\",\"owner\":"),
            format!("{full}x"),
            packed.to_string(),
        ] {
            assert_eq!(check(change.as_bytes()), None);
        }
    }
}
