//! Bounded durable fan-out. Each branch inherits only the explicitly attenuated grants.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};
wit_bindgen::generate!({path:"wit",world:"capability",generate_all});
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult, WaitState};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    branches: Vec<Branch>,
    timeout_ms: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Branch {
    name: String,
    target: String,
    contract: String,
    scopes: Vec<String>,
    inputs: BTreeMap<String, String>,
}
#[derive(Serialize, Deserialize)]
struct Join {
    children: Vec<(String, String)>,
    results: Map<String, Value>,
    deadline: u64,
}
fn identifier(s: &str) -> bool {
    !s.is_empty() && s.len() <= 80 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
fn now() -> Result<u64, ErrorCode> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ErrorCode::Internal)?
        .as_millis()
        .try_into()
        .map_err(|_| ErrorCode::Internal)
}
impl Plan {
    fn requests(
        &self,
        input: &Map<String, Value>,
        granted: &[String],
    ) -> Result<Vec<Vec<u8>>, ErrorCode> {
        if !(1..=8).contains(&self.branches.len()) || !(1..=86_400_000).contains(&self.timeout_ms) {
            return Err(ErrorCode::InvalidInput);
        }
        let mut names = BTreeSet::new();
        self.branches
            .iter()
            .map(|b| {
                if !identifier(&b.name)
                    || !names.insert(&b.name)
                    || !identifier(&b.target)
                    || b.contract.is_empty()
                    || b.contract.len() > 128
                    || b.scopes.len() > 64
                    || b.inputs.len() > 64
                {
                    return Err(ErrorCode::InvalidInput);
                }
                if !granted.contains(&format!("delegate:{}", b.target))
                    || !granted.contains(&format!("invoke:{}", b.target))
                    || b.scopes.iter().any(|s| !granted.contains(s))
                {
                    return Err(ErrorCode::Denied);
                }
                let projected = b
                    .inputs
                    .iter()
                    .map(|(dst, src)| {
                        Ok((
                            dst.clone(),
                            input.get(src).ok_or(ErrorCode::InvalidInput)?.clone(),
                        ))
                    })
                    .collect::<Result<Map<_, _>, ErrorCode>>()?;
                let bytes = serde_json::to_vec(&projected).map_err(|_| ErrorCode::Internal)?;
                if bytes.len() > 8192 {
                    return Err(ErrorCode::Exhausted);
                }
                Ok(bytes)
            })
            .collect()
    }
}
async fn step(
    ctx: Context,
    input: Vec<u8>,
    checkpoint: Option<Vec<u8>>,
) -> Result<StepResult, ErrorCode> {
    let join: Join = if let Some(bytes) = checkpoint {
        let mut join: Join = serde_json::from_slice(&bytes).map_err(|_| ErrorCode::Incompatible)?;
        let event: Value = serde_json::from_slice(&input).map_err(|_| ErrorCode::Incompatible)?;
        if event["type"] == "timer" {
            return Err(ErrorCode::Timeout);
        }
        let (name, child) = join
            .children
            .get(join.results.len())
            .ok_or(ErrorCode::Incompatible)?;
        if event["type"] != "child-completed" || event["child"] != *child {
            return Err(ErrorCode::Denied);
        }
        if event["status"] != "completed" {
            return Err(ErrorCode::Unavailable);
        }
        let output = event["output_json"]
            .as_str()
            .ok_or(ErrorCode::Incompatible)?;
        if output.len() > 4096 {
            return Err(ErrorCode::Exhausted);
        }
        join.results.insert(
            name.clone(),
            serde_json::from_str(output).map_err(|_| ErrorCode::Incompatible)?,
        );
        join
    } else {
        let app: Value = serde_json::from_slice(&fastgentic::definition::data::get_lowered())
            .map_err(|_| ErrorCode::Incompatible)?;
        let plan: Plan =
            serde_json::from_value(app["capabilities"][ctx.capability]["config"].clone())
                .map_err(|_| ErrorCode::InvalidInput)?;
        let args = serde_json::from_slice(&input).map_err(|_| ErrorCode::InvalidInput)?;
        let requests = plan.requests(&args, &ctx.scopes)?;
        let mut join = Join {
            children: Vec::new(),
            results: Map::new(),
            deadline: now()?
                .checked_add(plan.timeout_ms)
                .ok_or(ErrorCode::InvalidInput)?,
        };
        for (b, request) in plan.branches.into_iter().zip(requests) {
            let result = fastgentic::execution::delegation::spawn(
                b.target,
                b.contract,
                request,
                b.scopes,
                format!("branch-{}", b.name),
            )
            .await;
            let StepResult::Completed(id) = result else {
                return Ok(result);
            };
            join.children.push((
                b.name,
                String::from_utf8(id).map_err(|_| ErrorCode::Incompatible)?,
            ));
        }
        join
    };
    let Some((_, child)) = join.children.get(join.results.len()) else {
        return Ok(StepResult::Completed(
            serde_json::to_vec(&json!({"results":join.results}))
                .map_err(|_| ErrorCode::Internal)?,
        ));
    };
    let bytes = serde_json::to_vec(&join).map_err(|_| ErrorCode::Internal)?;
    if bytes.len() > 8192 {
        return Err(ErrorCode::Exhausted);
    }
    Ok(StepResult::Waiting(WaitState {
        checkpoint: bytes,
        subscription: format!("child:{child}"),
        deadline_unix_ms: Some(join.deadline),
    }))
}
struct Parallel;
#[path = "../../../../application_description.rs"]
mod application_description;
impl exports::fastgentic::runtime::application::Guest for Parallel {
    fn describe() -> Vec<u8> {
        application_description::describe(
            br#"{"kind":"fastgentic.parallel@1"}"#,
            &Self::export_definition(),
        )
    }
    fn export_definition() -> Vec<u8> {
        fastgentic::definition::data::get()
    }
    async fn step(ctx: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
        step(ctx, input, checkpoint).await.unwrap_or_else(|code| {
            StepResult::Failed(Failure {
                code,
                retryable: false,
            })
        })
    }
}
export!(Parallel);
fn main() {}
