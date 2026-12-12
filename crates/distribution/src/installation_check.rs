//! Native metadata/data-integrity checks used by the isolated Linux harness.
use super::*;
pub(super) fn oci_release_id(layout: &Path) -> Result<()> {
    let index = read(layout.join("index.json"))?;
    let id = index["manifests"][0]["digest"]
        .as_str()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .filter(|id| {
            id.len() == 64
                && id
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
        .ok_or("invalid OCI release digest")?;
    println!("{id}");
    Ok(())
}
pub(super) fn state(root: &Path) -> Result<()> {
    for (name, expected) in [("site", 1_i64), ("restored", 2)] {
        let connection = rusqlite::Connection::open_with_flags(
            root.join(name).join("state/executions.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        let count: i64 =
            connection.query_row("SELECT count(*) FROM executions", [], |row| row.get(0))?;
        if count != expected {
            return Err(
                format!("{name} independent execution count {count}; expected {expected}").into(),
            );
        }
        println!(
            "{}",
            json!({"stage":"independent-execution-count","site":name,"count":count,"passed":true})
        );
    }
    Ok(())
}
