//! Compose a non-authoritative draft from a signed instruction and exact-version passages.
include!("../guest.rs");
use serde::Deserialize;
use std::collections::BTreeMap;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Advice {
    #[serde(default)]
    case_id: String,
    resolver: Option<Resolver>,
    instruction: String,
    #[serde(default)]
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
struct Resolver {
    target: String,
    contract: String,
}
#[derive(Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Reference {
    version: u32,
    sha256: String,
}
type References = BTreeMap<String, Reference>;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Question {
    revision: Option<u64>,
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
async fn resolve(r: &Resolver, q: &Question, effect: &str) -> Result<References, StepResult> {
    let revision = q
        .revision
        .filter(|v| *v > 0)
        .ok_or_else(|| failure(ErrorCode::InvalidInput))?;
    let row = dispatch(
        &r.target,
        &r.contract,
        &json!({"case_id":q.case_id,"revision":revision}),
        effect,
    )
    .await?;
    if row["eligible"] != true {
        return Err(failure(ErrorCode::Denied));
    }
    let refs: References = serde_json::from_str(row["sources"].as_str().unwrap_or(""))
        .map_err(|_| failure(ErrorCode::Incompatible))?;
    if !(1..=4).contains(&refs.len())
        || refs.iter().any(|(name, r)| {
            name.is_empty()
                || name.len() > 80
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                || r.version == 0
                || r.sha256.len() != 64
                || !r.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        })
    {
        return Err(failure(ErrorCode::Denied));
    }
    Ok(refs)
}
async fn passage(
    cfg: &Advice,
    id: &str,
    version: u32,
    digest: Option<&str>,
) -> Result<serde_json::Value, StepResult> {
    let key = digest.unwrap_or(id);
    let doc = dispatch(
        &cfg.index,
        &cfg.index_contract,
        &json!({"op":"read","id":key,"version":version}),
        &format!("read-{id}"),
    )
    .await?;
    let c = &doc["citation"];
    if c["id"] != key
        || digest.is_some_and(|d| c["locator"]["sha256"] != d)
        || c["version"].as_u64() != Some(u64::from(version))
        || c["text"].as_str().is_none_or(|s| s.len() > 1600)
    {
        return Err(failure(ErrorCode::Incompatible));
    }
    Ok(json!({"id":id,"version":version,"text":c["text"]}))
}
async fn run(ctx: Context, bytes: &[u8]) -> Result<StepResult, StepResult> {
    let mut cfg: Advice = config(&ctx)?;
    if let Ok(req) = serde_json::from_slice::<SourceRequest>(bytes) {
        if cfg.resolver.is_some()
            || req.case_id != cfg.case_id
            || cfg.documents.get(&req.citation.id) != Some(&req.citation.version)
        {
            return Err(failure(ErrorCode::Denied));
        }
        let source = passage(&cfg, &req.citation.id, req.citation.version, None).await?;
        return Ok(StepResult::Completed(source.to_string().into_bytes()));
    }
    let req: Question =
        serde_json::from_slice(bytes).map_err(|_| failure(ErrorCode::InvalidInput))?;
    let mut sources = References::new();
    if let Some(r) = &cfg.resolver {
        if !cfg.case_id.is_empty() || !cfg.documents.is_empty() {
            return Err(failure(ErrorCode::Incompatible));
        }
        sources = resolve(r, &req, "resolve-sources").await?;
        cfg.documents = sources
            .iter()
            .map(|(k, v)| (k.clone(), v.version))
            .collect();
    } else if req.revision.is_some() || cfg.case_id != req.case_id {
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
        passages.push(
            passage(
                &cfg,
                id,
                *version,
                sources.get(id).map(|r| r.sha256.as_str()),
            )
            .await?,
        );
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
    if let Some(r) = &cfg.resolver
        && sources != resolve(r, &req, "verify-sources").await?
    {
        return Err(failure(ErrorCode::Denied));
    }
    Ok(StepResult::Completed(result.to_string().into_bytes()))
}
struct Advisory;
#[path = "../../../../application_description.rs"]
mod application_description;
impl exports::fastgentic::runtime::application::Guest for Advisory {
    fn describe() -> Vec<u8> {
        application_description::describe(
            br#"{"kind":"fastgentic.advisory@1"}"#,
            &Self::export_definition(),
        )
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
