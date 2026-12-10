//! Compose a non-authoritative draft from a signed instruction and exact-version passages.
include!("../guest.rs");
use serde::Deserialize;
use std::collections::BTreeMap;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Advice {
    case_id: String,
    instruction: String,
    documents: BTreeMap<String, u32>,
    model: String,
    model_contract: String,
    index: String,
    index_contract: String,
    output_tokens: u32,
    #[serde(default)]
    choices: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Question {
    case_id: String,
    question: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Citation {
    id: String,
    version: u32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceRequest {
    case_id: String,
    citation: Citation,
}
async fn passage(cfg: &Advice, id: &str, version: u32) -> Result<serde_json::Value, StepResult> {
    let doc = dispatch(
        &cfg.index,
        &cfg.index_contract,
        &json!({"op":"read","id":id,"version":version}),
        &format!("read-{id}"),
    )
    .await?;
    let c = &doc["citation"];
    if c["id"] != id
        || c["version"].as_u64() != Some(u64::from(version))
        || c["text"].as_str().is_none_or(|s| s.len() > 1600)
    {
        return Err(failure(ErrorCode::Incompatible));
    }
    Ok(json!({"id":id,"version":version,"text":c["text"]}))
}
async fn run(ctx: Context, bytes: &[u8]) -> Result<StepResult, StepResult> {
    let cfg: Advice = config(&ctx)?;
    if let Ok(req) = serde_json::from_slice::<SourceRequest>(bytes) {
        if req.case_id != cfg.case_id
            || cfg.documents.get(&req.citation.id) != Some(&req.citation.version)
        {
            return Err(failure(ErrorCode::Denied));
        }
        let source = passage(&cfg, &req.citation.id, req.citation.version).await?;
        return Ok(StepResult::Completed(source.to_string().into_bytes()));
    }
    let req: Question =
        serde_json::from_slice(bytes).map_err(|_| failure(ErrorCode::InvalidInput))?;
    if cfg.case_id != req.case_id {
        return Err(failure(ErrorCode::Denied));
    }
    if req.question.trim().is_empty()
        || req.question.len() > 700
        || !(1..=4).contains(&cfg.documents.len())
    {
        return Err(failure(ErrorCode::InvalidInput));
    }
    let mut passages = Vec::new();
    for (id, version) in &cfg.documents {
        passages.push(passage(&cfg, id, *version).await?);
    }
    let result=dispatch(&cfg.model,&cfg.model_contract,&json!({"instruction":cfg.instruction,"question":req.question,"passages":passages,"output_tokens":cfg.output_tokens,"choices":cfg.choices}),"draft").await?;
    if (!cfg.choices.is_empty() && !cfg.choices.iter().any(|c| result["text"] == *c))
        || result["status"] != "draft"
        || result["text"]
            .as_str()
            .is_none_or(|s| s.trim().is_empty() || s.len() > 2048)
        || result["citations"].as_array().is_none_or(|cs| {
            cs.is_empty()
                || cs.iter().any(|c| {
                    c["id"]
                        .as_str()
                        .and_then(|id| cfg.documents.get(id))
                        .map(|v| u64::from(*v))
                        != c["version"].as_u64()
                        || c["version"].as_u64().is_none()
                })
        })
    {
        return Err(failure(ErrorCode::Incompatible));
    }
    Ok(StepResult::Completed(result.to_string().into_bytes()))
}
struct Advisory;
impl exports::fastgentic::runtime::application::Guest for Advisory {
    fn describe() -> Vec<u8> {
        br#"{"kind":"fastgentic.advisory@1"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        definition()
    }
    async fn step(ctx: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
        if checkpoint.is_some() {
            return failure(ErrorCode::Incompatible);
        }
        run(ctx, &input).await.unwrap_or_else(|r| r)
    }
}
export!(Advisory);
fn main() {}
