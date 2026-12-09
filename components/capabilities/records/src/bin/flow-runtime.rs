use fastgentic_records::{
    flow::{Action, Checkpoint, Flow},
    *,
};
use serde_json::{Value, json};
use std::{future::Future, pin::Pin};
wit_bindgen::generate!({path:"wit",world:"capability",generate_all});
use fastgentic::runtime::{
    host,
    types::{Context, ErrorCode, Failure, StepResult, WaitState},
};
fn fail(code: ErrorCode) -> StepResult {
    StepResult::Failed(Failure {
        code,
        retryable: false,
    })
}
type Actions<'a> = Pin<Box<dyn Future<Output = Result<(), StepResult>> + 'a>>;
fn block<'a>(
    flow: &'a Flow,
    actions: &'a [Action],
    vars: &'a mut Vars,
    path: String,
    budget: &'a mut usize,
) -> Actions<'a> {
    Box::pin(async move {
        for (index, op) in actions.iter().enumerate() {
            *budget = budget
                .checked_sub(1)
                .ok_or_else(|| fail(ErrorCode::Exhausted))?;
            let at = format!("{path}.{index}");
            match op {
                Action::HumanChoice { .. } => return Err(fail(ErrorCode::Incompatible)),
                Action::Reject => return Err(fail(ErrorCode::InvalidInput)),
                Action::Set { into, value } => {
                    vars.insert(into.clone(), value.clone());
                }
                Action::Add { into, left, right } => {
                    let sum = vars
                        .get(left)
                        .and_then(Value::as_i64)
                        .zip(vars.get(right).and_then(Value::as_i64))
                        .and_then(|(a, b)| a.checked_add(b))
                        .ok_or_else(|| fail(ErrorCode::InvalidInput))?;
                    vars.insert(into.clone(), json!(sum));
                }
                Action::Branch {
                    field,
                    equals,
                    yes,
                    no,
                } => {
                    block(
                        flow,
                        if vars.get(field) == Some(equals) {
                            yes
                        } else {
                            no
                        },
                        vars,
                        at,
                        budget,
                    )
                    .await?
                }
                Action::ForEach {
                    items,
                    item,
                    limit,
                    body,
                } => {
                    let values = vars
                        .get(items)
                        .and_then(Value::as_array)
                        .filter(|a| a.len() <= *limit)
                        .ok_or_else(|| fail(ErrorCode::Exhausted))?
                        .clone();
                    for (i, v) in values.into_iter().enumerate() {
                        vars.insert(item.clone(), v);
                        block(flow, body, vars, format!("{at}.{i}"), budget).await?
                    }
                }
                Action::Call {
                    target,
                    contract,
                    input,
                    output,
                } => {
                    let data = project(input, vars).ok_or_else(|| fail(ErrorCode::InvalidInput))?;
                    let result = host::dispatch(
                        format!("invoke:{target}"),
                        target.clone(),
                        contract.clone(),
                        serde_json::to_vec(&data).unwrap(),
                        at,
                    )
                    .await;
                    let StepResult::Completed(bytes) = result else {
                        return Err(match result {
                            StepResult::Failed(_) => result,
                            _ => fail(ErrorCode::Incompatible),
                        });
                    };
                    let data: Vars = serde_json::from_slice(&bytes)
                        .map_err(|_| fail(ErrorCode::Incompatible))?;
                    for (src, dest) in output {
                        let v = data
                            .get(src)
                            .filter(|v| flow.fields[dest].fits(v))
                            .ok_or_else(|| fail(ErrorCode::Incompatible))?;
                        vars.insert(dest.clone(), v.clone());
                    }
                }
            }
        }
        Ok(())
    })
}
async fn run(
    ctx: Context,
    input: &[u8],
    checkpoint: Option<Vec<u8>>,
) -> Result<StepResult, StepResult> {
    let def: Value = serde_json::from_slice(&fastgentic::definition::data::get_lowered())
        .map_err(|_| fail(ErrorCode::Incompatible))?;
    let f: Flow = serde_json::from_value(def["capabilities"][ctx.capability]["config"].clone())
        .map_err(|_| fail(ErrorCode::Incompatible))?;
    if !f.validate() {
        return Err(fail(ErrorCode::Incompatible));
    }
    let mut state: Checkpoint = if let Some(bytes) = checkpoint {
        serde_json::from_slice(&bytes).map_err(|_| fail(ErrorCode::Incompatible))?
    } else {
        let vars: Vars =
            serde_json::from_slice(input).map_err(|_| fail(ErrorCode::InvalidInput))?;
        let inputs = f.inputs.iter().map(|k| (k.clone(), f.fields[k])).collect();
        if !check(&inputs, &vars) {
            return Err(fail(ErrorCode::InvalidInput));
        }
        Checkpoint {
            step: 0,
            vars,
            waiting_until: None,
        }
    };
    let op = f
        .steps
        .get(state.step)
        .ok_or_else(|| fail(ErrorCode::Incompatible))?;
    if let Action::HumanChoice {
        when,
        assignee,
        subscription,
        choices,
        into,
        timeout_ms,
    } = op
    {
        if when
            .as_ref()
            .is_none_or(|field| state.vars.get(field).and_then(Value::as_bool) == Some(true))
        {
            let now: u64 = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| fail(ErrorCode::Internal))?
                .as_millis()
                .try_into()
                .map_err(|_| fail(ErrorCode::Internal))?;
            let delivered = state.waiting_until.is_some();
            let deadline = *state
                .waiting_until
                .get_or_insert(now.saturating_add(*timeout_ms));
            if now >= deadline {
                return Err(fail(ErrorCode::Timeout));
            }
            let event: Option<Value> = delivered
                .then(|| serde_json::from_slice(input).ok())
                .flatten();
            let answer = event
                .as_ref()
                .filter(|e| {
                    e["producer"] == *assignee
                        && e["event_id"].as_str().is_some_and(|s| !s.is_empty())
                })
                .and_then(|e| e["payload"].as_object())
                .filter(|p| p.len() == 1)
                .and_then(|p| p.get("choice")?.as_str())
                .filter(|s| choices.contains(*s));
            if let Some(choice) = answer {
                state.vars.insert(into.clone(), json!(choice));
                state.waiting_until = None;
            } else {
                let checkpoint =
                    serde_json::to_vec(&state).map_err(|_| fail(ErrorCode::Internal))?;
                if checkpoint.len() > 8192 {
                    return Err(fail(ErrorCode::Exhausted));
                }
                return Ok(StepResult::Waiting(WaitState {
                    checkpoint,
                    subscription: subscription.clone(),
                    deadline_unix_ms: Some(deadline),
                }));
            }
        }
    } else {
        let mut budget = 256;
        block(
            &f,
            std::slice::from_ref(op),
            &mut state.vars,
            state.step.to_string(),
            &mut budget,
        )
        .await?;
    }
    state.step += 1;
    if state.step < f.steps.len() {
        let cp = serde_json::to_vec(&state).unwrap();
        if cp.len() > 8192 {
            return Err(fail(ErrorCode::Exhausted));
        }
        Ok(StepResult::Runnable(cp))
    } else {
        let out = project(&f.outputs, &state.vars).ok_or_else(|| fail(ErrorCode::Incompatible))?;
        Ok(StepResult::Completed(serde_json::to_vec(&out).unwrap()))
    }
}
struct Steps;
impl exports::fastgentic::runtime::application::Guest for Steps {
    fn describe() -> Vec<u8> {
        br#"{"kind":"fastgentic.flow@1"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        fastgentic::definition::data::get()
    }
    async fn step(ctx: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
        run(ctx, &input, checkpoint).await.unwrap_or_else(|r| r)
    }
}
export!(Steps);
fn main() {}
