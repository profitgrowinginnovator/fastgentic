//! Adapter for the existing signed work_item integration driver. Only the
//! fixed queries below cross the boundary from private state to measurements.
use crate::{Facts, Observation, Spec, child::Driver, hash};
use rig_evals::TargetError;
use serde_json::{Value, json};
use std::{fs, path::Path};
use tokio::process::Command;

async fn query(path: &Path, sql: &str) -> Result<serde_json::Value, TargetError> {
    let out = Driver::start(
        Command::new("sqlite3")
            .args(["-init", "/dev/null", "-readonly", "-json"])
            .arg(path)
            .arg(sql),
    )?
    .finish()
    .await?;
    let mut rows: Vec<Value> = serde_json::from_slice(&out)?;
    if rows.len() != 1 {
        return Err("expected one execution".into());
    }
    Ok(rows.remove(0))
}

fn decode(x: &Value) -> Result<Value, TargetError> {
    Ok(serde_json::from_str(x.as_str().ok_or("missing JSON")?)?)
}
pub async fn execute(
    driver: &Path,
    test: &str,
    specs: &[Spec],
) -> Result<Vec<Observation>, TargetError> {
    let child = Driver::start(Command::new(driver).args(["--exact", test, "--ignored"]))?;
    let pid = child.id()?;
    let paths = specs
        .iter()
        .map(|s| std::path::PathBuf::from(format!("target/work-proof-{}-{pid}", s.id)))
        .collect::<Vec<_>>();
    if paths.iter().any(|p| p.exists()) {
        return Err("proof directory collision".into());
    }
    let stdout = child.finish().await?;
    if !String::from_utf8_lossy(&stdout)
        .lines()
        .any(|l| l.starts_with("test result: ok. 1 passed; 0 failed; 0 ignored;"))
    {
        return Err("driver failed".into());
    }
    let mut facts = vec![];
    for (base, spec) in paths.iter().zip(specs) {
        facts.push(observe(base, spec).await?);
    }
    Ok(facts)
}
async fn observe(base: &Path, spec: &Spec) -> Result<Observation, TargetError> {
    let app = hash(&fs::read(base.join("app/application.wasm"))?);
    let row=query(&base.join("state/executions.sqlite"),r#"
 SELECT id,tenant,revision,
 (SELECT json_group_array(json_object('id',effect_id,'receipt',cast(receipt as text))) FROM (select * from effects order by effect_id)) as journal, json_extract(record,'$.application_digest') AS app,
 json_extract(record,'$.policy_ref') AS policy,
 json_extract(record,'$.output_json') AS result,
 json_extract(record,'$.input_json') AS arguments,
 (SELECT count(*) FROM effects) AS effects,
 (SELECT count(DISTINCT effect_id) FROM effects WHERE tenant=e.tenant AND execution=e.id AND state='receipt' AND target='workforce') AS receipts
 FROM executions e WHERE status='Completed'"#).await?;
    let work=query(&base.join("people/workforce.db"),r#"
 SELECT tenant,queue,w.task,w.revision,w.requester,
 json_extract(state,'$.proposal') AS proposal,json_extract(state,'$.policy') AS policy,
 (select cast(receipt as text) from work_event limit 1) AS event,
 (select json_group_array(json_object('actor',actor,'revision',revision,'binding',binding,'choice',json_extract(payload,'$.choice'))) from (select * from work_audit where action='decide' and task=w.task and tenant=w.tenant order by revision)) AS votes,
 json_extract(state,'$.outcome') AS outcome,
 json_extract(state,'$.proposal.facts') AS facts,
 (SELECT count(DISTINCT actor) FROM work_audit WHERE action='decide' AND actor!=w.requester AND tenant=w.tenant AND task=w.task) AS reviewers,
 (SELECT count(*) FROM work_event) AS events,
 (SELECT count(*) FROM work_event WHERE tenant=w.tenant AND task=w.task) AS matching
 FROM work_item w WHERE terminal=1"#).await?;
    let output: serde_json::Value = serde_json::from_str(row["result"].as_str().ok_or("result")?)?;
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
    let proposal = decode(&work["proposal"])?;
    let event = decode(&work["event"])?;
    let votes = decode(&work["votes"])?;
    let policy = hash(work["policy"].as_str().ok_or("policy")?.as_bytes());
    let definition: Value = serde_json::from_slice(&fs::read(base.join("app/definition.json"))?)?;
    let config = &definition["capabilities"]["review"];
    let authorized = config["permissions"]
        .as_array()
        .is_some_and(|g| g.contains(&json!(format!("workforce:start:{policy}"))));
    if !authorized
        || decode(&work["policy"])? != config["config"]["steps"][0]["policy"]
        || proposal["facts"] != data
        || ["subject", "effect", "document"]
            .iter()
            .any(|k| input[*k] != proposal[*k])
        || event["proposal"] != proposal
        || event["task"] != work["task"]
        || event["policy"] != policy
        || event["outcome"] != work["outcome"]
        || event["revision"] != work["revision"]
    {
        return Err("receipt mismatch".into());
    }
    let evidence = verify(&decode(&row["journal"])?, &votes, &event, &work)?;
    let facts = Facts {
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
    };
    Ok(Observation {
        facts,
        evidence: json!({"execution_sha256":hash(&serde_json::to_vec(&row)?),"revision":row["revision"],"effects":evidence,"event_sha256":hash(&serde_json::to_vec(&event)?),"policy_sha256":policy}),
    })
}

fn verify(
    journal: &Value,
    votes: &Value,
    event: &Value,
    work: &Value,
) -> Result<Vec<String>, TargetError> {
    let votes = votes.as_array().ok_or("votes")?;
    let last = votes.last().ok_or("empty vote")?;
    let actors = votes
        .iter()
        .map(|v| v["actor"].as_str().ok_or("actor"))
        .collect::<Result<Vec<_>, _>>()?;
    let approvals = if event["outcome"] == "approve" {
        json!(actors)
    } else {
        json!([])
    };
    if votes.len() as u64 != work["reviewers"].as_u64().ok_or("count")?
        || votes
            .iter()
            .any(|v| v["actor"] == work["requester"] || v["choice"] != event["outcome"])
        || last["actor"] != event["reviewer"]
        || last["revision"] != event["revision"]
        || last["binding"] != event["binding"]
        || event["approvals"] != approvals
    {
        return Err("receipt mismatch".into());
    }
    let entries = journal.as_array().ok_or("effects")?;
    if entries.is_empty() {
        return Err("empty effects".into());
    }
    let mut hashes = vec![];
    for (i, entry) in entries.iter().enumerate() {
        let receipt = decode(&entry["receipt"])?;
        let completed: Vec<u8> = serde_json::from_value(receipt["completed"].clone())?;
        let result: Value = serde_json::from_slice(&completed)?;
        if receipt.as_object().is_none_or(|r| r.len() != 1)
            || result["task"] != event["task"]
            || (if i + 1 == entries.len() {
                result != *event
            } else {
                !result["outcome"].is_null()
            })
        {
            return Err("receipt mismatch".into());
        }
        hashes.push(hash(&serde_json::to_vec(entry)?));
    }
    Ok(hashes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "provide a fresh signed integration driver PID"]
    async fn audit_signed_work() {
        let pid = std::env::var("EVALUATION_PID")
            .unwrap()
            .parse::<u32>()
            .unwrap();
        let p = crate::plan(include_bytes!("../work.json")).unwrap();
        for spec in &p.cases {
            let dir = format!("target/work-proof-{}-{pid}", spec.id);
            let base = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(dir);
            let observed = observe(&base, spec).await.unwrap();
            assert_eq!(json!(observed.facts), json!(spec.expected));
            assert_eq!(
                observed.evidence["effects"].as_array().unwrap().len() as u64,
                spec.expected.receipts
            )
        }
    }
    #[test]
    fn changed_votes_or_failed_receipts_never_count() {
        let work = json!({"reviewers":1,"requester":"a"});
        let event = json!({"task":"t","outcome":"approve","binding":"b","reviewer":"r","revision":3,"approvals":["r"]});
        let mut votes = json!([{"choice":"approve","actor":"r","binding":"b","revision":3}]);
        let journal = json!([{"id":"x","receipt":json!({"completed":serde_json::to_vec(&event).unwrap()}).to_string()}]);
        assert!(verify(&journal, &votes, &event, &work).is_ok());
        assert!(
            verify(
                &json!([{"receipt":"{\"failed\":true}"}]),
                &votes,
                &event,
                &work
            )
            .is_err()
        );
        votes[0]["choice"] = json!("reject");
        assert!(verify(&journal, &votes, &event, &work).is_err());
        votes[0]["choice"] = json!("approve");
        votes[0]["binding"] = json!("stale");
        assert!(verify(&journal, &votes, &event, &work).is_err());
    }
}
