//! Adapter for the existing signed work_item integration driver. Only the
//! fixed queries below cross the boundary from private state to measurements.
use crate::{Facts, Spec, hash};
use rig_evals::TargetError;
use std::{fs, path::Path, process::Stdio};
use tokio::process::Command;

async fn query(path: &Path, sql: &str) -> Result<serde_json::Value, TargetError> {
    let out = Command::new("sqlite3")
        .args(["-init", "/dev/null", "-readonly", "-json"])
        .arg(path)
        .arg(sql)
        .kill_on_drop(true)
        .output()
        .await?;
    if !out.status.success() || out.stdout.len() > 16384 {
        return Err("receipt query failed".into());
    }
    let mut rows: Vec<serde_json::Value> = serde_json::from_slice(&out.stdout)?;
    if rows.len() != 1 {
        return Err("expected one execution".into());
    }
    Ok(rows.remove(0))
}

pub async fn execute(driver: &Path, specs: &[Spec]) -> Result<Vec<Facts>, TargetError> {
    let mut child = Command::new(driver)
        .args(["--exact", "work::signed_work", "--ignored"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let pid = child.id().ok_or("missing process")?;
    let paths = specs
        .iter()
        .map(|s| std::path::PathBuf::from(format!("target/work-proof-{}-{pid}", s.id)))
        .collect::<Vec<_>>();
    if paths.iter().any(|p| p.exists()) {
        return Err("proof directory collision".into());
    }
    if !child.wait().await?.success() {
        return Err("signed driver failed".into());
    }
    let mut facts = vec![];
    for (base, spec) in paths.iter().zip(specs) {
        let app = hash(&fs::read(base.join("app/application.wasm"))?);
        let row=query(&base.join("state/executions.sqlite"),r#"
 SELECT id,tenant, json_extract(record,'$.application_digest') AS app,
 json_extract(record,'$.policy_ref') AS policy,
 json_extract(record,'$.output_json') AS result,
 json_extract(record,'$.input_json') AS arguments,
 (SELECT count(*) FROM effects) AS effects,
 (SELECT count(DISTINCT effect_id) FROM effects WHERE tenant=e.tenant AND execution=e.id AND state='receipt' AND target='workforce') AS receipts
 FROM executions e WHERE status='Completed'"#).await?;
        let work=query(&base.join("people/workforce.db"),r#"
 SELECT tenant,queue,json_extract(state,'$.outcome') AS outcome,
 json_extract(state,'$.proposal.facts') AS facts,
 (SELECT count(DISTINCT actor) FROM work_audit WHERE action='decide' AND actor!=w.requester AND tenant=w.tenant AND task=w.task) AS reviewers,
 (SELECT count(*) FROM work_event) AS events,
 (SELECT count(*) FROM work_event WHERE tenant=w.tenant AND task=w.task) AS matching
 FROM work_item w WHERE terminal=1"#).await?;
        let output: serde_json::Value =
            serde_json::from_str(row["result"].as_str().ok_or("result")?)?;
        let input: serde_json::Value =
            serde_json::from_str(row["arguments"].as_str().ok_or("arguments")?)?;
        let data: serde_json::Value = serde_json::from_str(work["facts"].as_str().ok_or("facts")?)?;
        if row["app"] != app
            || row["id"] != spec.id
            || work["queue"] != spec.id
            || row["tenant"] != "acme"
            || work["tenant"] != row["tenant"]
            || row["policy"] != "policy@1"
            || row["effects"] != row["receipts"]
            || work["matching"] != 1
            || work["events"] != 1
            || work["outcome"] != output["decision"]
            || input[&spec.field] != data[&spec.field]
        {
            return Err("unbound outcome".into());
        }
        facts.push(Facts {
            approved: match output["decision"].as_str() {
                Some("approve") => true,
                Some("reject") => false,
                _ => return Err("decision".into()),
            },
            released: output["released"].as_bool().ok_or("release")?,
            reviewers: work["reviewers"].as_u64().ok_or("reviewers")?,
            amount_minor: data[&spec.field]
                .as_i64()
                .and_then(|x| x.checked_mul(spec.scale))
                .ok_or("amount")?,
            receipts: row["receipts"].as_u64().ok_or("receipts")?,
            events: 1,
            app,
        });
    }
    Ok(facts)
}
