include!("../guest.rs");
include!("../viewer.rs");
use serde::Deserialize;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    knowledge: String,
    knowledge_contract: String,
    model: String,
    model_contract: String,
    policy: String,
    findings: Option<Vec<String>>,
    review_amount: u64,
    max_tokens: u32,
    output_tokens: u32,
    max_tools: u8,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Invoice {
    amount: u64,
    duplicate: Option<bool>,
    note: String,
}
use fastgentic_ai_capabilities::{Rejection, authorize_reply};
async fn run(
    ctx: Context,
    input: &[u8],
    checkpoint: Option<Vec<u8>>,
) -> Result<StepResult, StepResult> {
    let cfg: Config = config(&ctx)?;
    let facts: Value =
        serde_json::from_slice(input).map_err(|_| failure(ErrorCode::InvalidInput))?;
    let invoice: Invoice =
        serde_json::from_value(facts.clone()).map_err(|_| failure(ErrorCode::InvalidInput))?;
    if invoice.amount > 9_007_199_254_740_991
        || facts.get("duplicate").is_none()
        || invoice.note.len() > 512
    {
        return Err(failure(ErrorCode::InvalidInput));
    }
    if cfg.max_tools == 0
        || cfg.output_tokens == 0
        || cfg.output_tokens > 64
        || cfg.max_tokens < cfg.output_tokens + 1024
    {
        return Err(failure(ErrorCode::Exhausted));
    }
    let identity = json!({"tenant":ctx.tenant,"actor":ctx.actor,"grants":ctx.scopes});
    // Resume retrieves recorded effects only under the same effective identity.
    if let Some(bytes) = &checkpoint {
        let prior: Value =
            serde_json::from_slice(bytes).map_err(|_| failure(ErrorCode::Incompatible))?;
        if prior != identity {
            return Err(failure(ErrorCode::Denied));
        }
    }
    let lookup = json!({"op":"search","query":facts.to_string(),"viewer":viewer(&ctx)});
    let evidence = dispatch(
        &cfg.knowledge,
        &cfg.knowledge_contract,
        &lookup,
        "policy-search",
    )
    .await?;
    let hits = evidence["citations"]
        .as_array()
        .filter(|v| !v.is_empty() && v.len() <= 4)
        .ok_or_else(|| failure(ErrorCode::Unavailable))?;
    let mut prompt = json!({"op":"assess","facts":facts,"citations":hits,"policy":cfg.policy,
        "context_tokens":1024,"output_tokens":cfg.output_tokens,"max_tokens":cfg.max_tokens});
    if let Some(labels) = &cfg.findings {
        prompt["findings"] = json!(labels);
    }
    let model = dispatch(&cfg.model, &cfg.model_contract, &prompt, "model-assessment").await?;
    let reply = authorize_reply(
        model.clone(),
        hits.len(),
        cfg.max_tools,
        cfg.output_tokens,
        cfg.max_tokens,
    )
    .map_err(|r| {
        failure(match r {
            Rejection::Forbidden => ErrorCode::Denied,
            Rejection::Budget => ErrorCode::Exhausted,
            Rejection::Invalid => ErrorCode::Incompatible,
        })
    })?;
    if !reply.matches_findings(cfg.findings.as_deref()) {
        return Err(failure(ErrorCode::Incompatible));
    }
    if checkpoint.is_none() {
        return Ok(StepResult::Runnable(identity.to_string().into_bytes()));
    }
    let mut citations = Vec::new();
    for (i, hit) in hits.iter().enumerate() {
        // A fresh effect reauthorizes the version after the checkpoint, prior to disclosure.
        let body = json!({"op":"read","id":hit["id"],"version":hit["version"]});
        let current = dispatch(
            &cfg.knowledge,
            &cfg.knowledge_contract,
            &body,
            &format!("confirm-{i}"),
        )
        .await?;
        if current["citation"] != *hit {
            return Err(failure(ErrorCode::Conflict));
        }
        citations.push(json!({"id":hit["id"],"version":hit["version"]}));
    }
    let mandatory = invoice.amount >= cfg.review_amount || invoice.duplicate != Some(false);
    let mut result = json!({"recommendation":if mandatory{"review"}else{&reply.decision},"mandatory_review":mandatory,
        "model":model["model"],"tokens":model["tokens"],"citations":citations,"tool":reply.tool});
    if let Some(finding) = reply.finding {
        result["finding"] = json!(finding);
    }
    if reply.tool == "read_citation" {
        // The only selectable tool is a read of an already authorized cited version.
        let first = &citations[0];
        let read = dispatch(
            &cfg.knowledge,
            &cfg.knowledge_contract,
            &json!({"op":"read","id":first["id"],"version":first["version"]}),
            "selected-read",
        )
        .await?;
        if read["citation"] != hits[0] {
            return Err(failure(ErrorCode::Conflict));
        }
        result["selected_citation"] = first.clone();
    }
    Ok(StepResult::Completed(result.to_string().into_bytes()))
}
struct Agent;
impl exports::fastgentic::runtime::application::Guest for Agent {
    fn describe() -> Vec<u8> {
        br#"{"kind":"fastgentic.agent@1"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        definition()
    }
    async fn step(ctx: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
        run(ctx, &input, checkpoint).await.unwrap_or_else(|e| e)
    }
}
export!(Agent);
fn main() {}
