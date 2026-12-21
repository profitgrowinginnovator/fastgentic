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
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "kind":"fastgentic.sor@1","config":config,"permissions":["fs:sql","invoke:sql",grant]
        }))?
    );
    Ok(())
}
