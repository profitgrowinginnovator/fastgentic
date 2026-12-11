include!("../guest.rs");
include!("../viewer.rs");
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Knowledge {
    index: String,
    contract: String,
    top_k: usize,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Query {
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
    let request = match query {
        Query::Search {
            query,
            viewer: expected,
        } if !query.is_empty() && query.len() <= 2048 && (1..=4).contains(&cfg.top_k) => {
            if expected.is_some_and(|v| v != viewer(&ctx)) {
                return Err(failure(ErrorCode::Denied));
            }
            json!({"op":"search","query":query,"k":cfg.top_k})
        }
        Query::Read { id, version } => json!({"op":"read","id":id,"version":version}),
        _ => return Err(failure(ErrorCode::InvalidInput)),
    };
    let result = dispatch(&cfg.index, &cfg.contract, &request, "index").await?;
    Ok(StepResult::Completed(result.to_string().into_bytes()))
}
struct Rag;
impl exports::fastgentic::runtime::application::Guest for Rag {
    fn describe() -> Vec<u8> {
        br#"{"kind":"fastgentic.knowledge@1"}"#.to_vec()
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
