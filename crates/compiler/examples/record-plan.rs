//! Offline authoring aid. Print a capability proposal for operator review.
use fastgentic_records::catalog::Plan;
use std::io::Read;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("expected a record plan JSON path")?;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(12001)
        .read_to_end(&mut bytes)?;
    let config = fastgentic_compiler::json::parse_bounded(&bytes, 12000)?;
    let plan: Plan = serde_json::from_value(config.clone())?;
    plan.contract()
        .map_err(|e| format!("invalid record plan ({e:?})"))?;
    let grant = plan.grant().map_err(|_| "cannot pin record plan")?;
    let mut permissions = vec!["fs:sql".to_string(), "invoke:sql".to_string(), grant];
    for case in std::env::args().skip(2) {
        permissions.push(
            plan.case_grant(&case)
                .map_err(|_| "invalid case membership")?,
        );
    }
    if plan.requires_membership() && permissions.len() == 3 {
        return Err("provide at least one approved case ID after the plan path".into());
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "kind":"fastgentic.sor@1","config":config,"permissions":permissions
        }))?
    );
    Ok(())
}
