include!("../guest.rs");
include!("../viewer.rs");
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Knowledge {
    index: String,
    contract: String,
    top_k: usize,
    collection: Option<Collection>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Collection {
    access: String,
    mime_types: Vec<String>,
    minimum_matches: usize,
    max_bytes: usize,
    chunk_bytes: usize,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Query {
    Ingest {
        id: String,
        expected: u64,
        mime: String,
        content_base64: String,
        page: Option<u32>,
        pointer: Option<String>,
        start: usize,
        end: usize,
    },
    Delete {
        id: String,
        expected: u64,
    },
    Search {
        query: String,
        viewer: Option<Value>,
    },
    Read {
        id: String,
        version: u64,
    },
}
async fn run(ctx: Context, input: &[u8]) -> Result<StepResult, StepResult> {
    let cfg: Knowledge = config(&ctx)?;
    let query: Query =
        serde_json::from_slice(input).map_err(|_| failure(ErrorCode::InvalidInput))?;
    if let Some(c) = &cfg.collection {
        if !(1..=16).contains(&c.minimum_matches)
            || !(1..=9216).contains(&c.max_bytes)
            || !(1..=768).contains(&c.chunk_bytes)
            || c.mime_types.is_empty()
            || c.mime_types.len() > 4
        {
            return Err(failure(ErrorCode::Incompatible));
        }
        if !ctx.scopes.contains(&format!("document:{}", c.access)) {
            // A definitive refusal before dispatch is a known receipt. A
            // failed downstream effect would instead require reconciliation.
            return Ok(StepResult::Completed(
                json!({"status":"rejected","code":"denied"})
                    .to_string()
                    .into_bytes(),
            ));
        }
    }
    let request = match query {
        Query::Ingest {
            id,
            expected,
            mime,
            content_base64,
            page,
            pointer,
            start,
            end,
        } => {
            let c = cfg
                .collection
                .as_ref()
                .ok_or_else(|| failure(ErrorCode::Denied))?;
            let len = content_base64.len() / 4 * 3;
            let padding = content_base64
                .bytes()
                .rev()
                .take_while(|b| *b == b'=')
                .count();
            if !c.mime_types.contains(&mime)
                || !content_base64.len().is_multiple_of(4)
                || padding > 2
                || len.saturating_sub(padding) > c.max_bytes
                || end <= start
                || end - start > c.chunk_bytes
            {
                return Err(failure(ErrorCode::InvalidInput));
            }
            json!({"op":"ingest","id":id,"expected":expected,"access":c.access,"source":{"mime":mime,"content_base64":content_base64,"page":page,"pointer":pointer,"start":start,"end":end}})
        }
        Query::Delete { id, expected } if cfg.collection.is_some() => {
            json!({"op":"delete","id":id,"expected":expected})
        }
        Query::Search {
            query,
            viewer: expected,
        } if !query.is_empty() && query.len() <= 2048 && (1..=4).contains(&cfg.top_k) => {
            if expected.is_some_and(|v| v != viewer(&ctx)) {
                return Err(failure(ErrorCode::Denied));
            }
            let mut request = json!({"op":"search","query":query,"k":cfg.top_k});
            if let Some(c) = &cfg.collection {
                request["minimum_matches"] = json!(c.minimum_matches);
            }
            request
        }
        Query::Read { id, version } => json!({"op":"read","id":id,"version":version}),
        _ => return Err(failure(ErrorCode::InvalidInput)),
    };
    let result = dispatch(&cfg.index, &cfg.contract, &request, "index").await?;
    Ok(StepResult::Completed(result.to_string().into_bytes()))
}
struct Rag;
#[path = "../../../../application_description.rs"]
mod application_description;
impl exports::fastgentic::runtime::application::Guest for Rag {
    fn describe() -> Vec<u8> {
        application_description::describe(
            br#"{"kind":"fastgentic.knowledge@1"}"#,
            &Self::export_definition(),
        )
    }
    fn export_definition() -> Vec<u8> {
        definition()
    }
    async fn step(ctx: Context, input: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        run(ctx, &input).await.unwrap_or_else(|e| e)
    }
}
export!(Rag);
fn main() {}
