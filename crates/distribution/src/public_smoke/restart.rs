//! Compare logical rows only while both owned supervisors are stopped.
//! Do not export session data, open a writer or replay any command.
use super::*;
use rusqlite::{Connection, OpenFlags, types::ValueRef};

pub(super) fn snapshot(entry: &Value, session: &Path) -> Result<BTreeMap<String, [u8; 32]>> {
    let mut result = BTreeMap::new();
    let Some(spec) = entry.get("restart_evidence") else {
        return Ok(result);
    };
    let relative = Path::new(field(spec, "database")?);
    if relative
        .components()
        .any(|part| !matches!(part, std::path::Component::Normal(_)))
    {
        return Err("unsafe restart evidence path".into());
    }
    let path = session.join(relative).canonicalize()?;
    if !path.starts_with(session.canonicalize()?) || !path.is_file() {
        return Err("restart evidence outside session".into());
    }
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; BEGIN")?;
    let tables = spec["tables"]
        .as_array()
        .ok_or("missing restart evidence tables")?;
    if !(1..=32).contains(&tables.len()) {
        return Err("invalid restart evidence count".into());
    }
    for table in tables {
        let name = table.as_str().ok_or("invalid restart evidence table")?;
        if name.is_empty()
            || name.len() > 128
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || result.contains_key(name)
        {
            return Err("invalid restart evidence table".into());
        }
        let mut query = db.prepare(&format!("SELECT * FROM \"{name}\" LIMIT 10001"))?;
        let width = query.column_count();
        let mut rows = query.query([])?;
        let mut hashes = Vec::new();
        while let Some(row) = rows.next()? {
            let mut hash = Sha256::new();
            for i in 0..width {
                match row.get_ref(i)? {
                    ValueRef::Null => hash.update([0]),
                    ValueRef::Integer(n) => {
                        hash.update([1]);
                        hash.update(n.to_le_bytes());
                    }
                    ValueRef::Real(n) => {
                        hash.update([2]);
                        hash.update(n.to_le_bytes());
                    }
                    v @ (ValueRef::Text(bytes) | ValueRef::Blob(bytes)) => {
                        hash.update([if matches!(v, ValueRef::Text(_)) { 3 } else { 4 }]);
                        hash.update((bytes.len() as u64).to_le_bytes());
                        hash.update(bytes);
                    }
                }
            }
            hashes.push(hash.finalize());
        }
        if !(1..=10000).contains(&hashes.len()) {
            return Err("missing or excessive restart evidence".into());
        }
        hashes.sort_unstable();
        let mut digest = Sha256::new();
        for hash in hashes {
            digest.update(hash);
        }
        result.insert(name.to_owned(), digest.finalize().into());
    }
    Ok(result)
}

pub(super) fn verify(
    entry: &Value,
    session: &Path,
    before: &BTreeMap<String, [u8; 32]>,
) -> Result<()> {
    if &snapshot(entry, session)? != before {
        return Err("durable records or receipts changed during resume".into());
    }
    if !before.is_empty() {
        println!(
            "{}",
            json!({"stage":"resume-receipts","tables":before.len(),"passed":true})
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restart_detects_rewrites_and_duplicates_without_row_order_dependency() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let db = Connection::open(dir.path().join("test.sqlite"))?;
        let mut entry =
            json!({"restart_evidence":{"database":"test.sqlite","tables":["receipts"]}});
        let capture = |entry: &Value| snapshot(entry, dir.path());
        db.execute_batch("CREATE TABLE receipts(a,b)")?;
        assert!(capture(&entry).is_err());
        db.execute_batch("INSERT INTO receipts VALUES ('ab','c'),(1,NULL)")?;
        let before = capture(&entry)?;
        db.execute_batch("DELETE FROM receipts; INSERT INTO receipts VALUES (1,NULL),('ab','c')")?;
        verify(&entry, dir.path(), &before)?;
        for update in [
            "UPDATE receipts SET a='a',b='bc' WHERE a='ab'",
            "UPDATE receipts SET a='1' WHERE a=1",
            "INSERT INTO receipts VALUES (1,NULL)",
            "DELETE FROM receipts WHERE a=1",
        ] {
            db.execute_batch("BEGIN")?;
            db.execute_batch(update)?;
            db.execute_batch("COMMIT")?;
            assert!(verify(&entry, dir.path(), &before).is_err());
            db.execute_batch(
                "DELETE FROM receipts; INSERT INTO receipts VALUES (1,NULL),('ab','c')",
            )?;
        }
        entry["restart_evidence"]["tables"] = json!(["receipts; DROP TABLE receipts"]);
        assert!(capture(&entry).is_err());
        entry["restart_evidence"]["database"] = json!("../test.sqlite");
        assert!(capture(&entry).is_err());
        Ok(())
    }
}
