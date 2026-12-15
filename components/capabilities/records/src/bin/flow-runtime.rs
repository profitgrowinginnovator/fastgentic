use fastgentic_records::{
    flow::{Action, Checkpoint, ChildWait, Flow},
    *,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    future::Future,
    pin::Pin,
    time::{SystemTime, UNIX_EPOCH},
};
wit_bindgen::generate!({path:"wit",world:"durable-flow",generate_all});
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
fn now_ms() -> Result<u64, StepResult> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| duration.as_millis().try_into().ok())
        .ok_or_else(|| fail(ErrorCode::Internal))
}

fn wait(state: &Checkpoint, subscription: String, deadline: u64) -> Result<StepResult, StepResult> {
    let checkpoint = serde_json::to_vec(state).map_err(|_| fail(ErrorCode::Internal))?;
    if checkpoint.len() > 8192 {
        return Err(fail(ErrorCode::Exhausted));
    }
    Ok(StepResult::Waiting(WaitState {
        checkpoint,
        subscription,
        deadline_unix_ms: Some(deadline),
    }))
}

fn bind_output(
    flow: &Flow,
    output: &BTreeMap<String, String>,
    vars: &mut Vars,
    bytes: &[u8],
) -> Result<(), StepResult> {
    let data: Value = serde_json::from_slice(bytes).map_err(|_| fail(ErrorCode::Incompatible))?;
    if !data.is_object() {
        return Err(fail(ErrorCode::Incompatible));
    }
    for (src, dest) in output {
        let selected = if src.starts_with('/') {
            data.pointer(src)
        } else {
            data.get(src)
        };
        let value = selected
            .filter(|value| flow.fields[dest].fits(value))
            .ok_or_else(|| fail(ErrorCode::Incompatible))?;
        vars.insert(dest.clone(), value.clone());
    }
    Ok(())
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
                Action::HumanChoice { .. } | Action::Call { child: Some(_), .. } => {
                    return Err(fail(ErrorCode::Incompatible));
                }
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
                    child: None,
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
                    bind_output(flow, output, vars, &bytes)?;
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
            child: None,
        }
    };
    let op = f
        .steps
        .get(state.step)
        .ok_or_else(|| fail(ErrorCode::Incompatible))?;
    if let Action::HumanChoice {
        when,
        assignee,
        independent,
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
            if *independent && ctx.actor == *assignee {
                return Err(fail(ErrorCode::Denied));
            }
            let now = now_ms()?;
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
                return wait(&state, subscription.clone(), deadline);
            }
        }
    } else if let Action::Call {
        target,
        contract,
        input: mapping,
        output,
        child: Some(policy),
    } = op
    {
        if !ctx.scopes.contains(&format!("delegate:{target}"))
            || !ctx.scopes.contains(&format!("invoke:{target}"))
            || policy
                .scopes
                .iter()
                .any(|scope| !ctx.scopes.contains(scope))
        {
            return Err(fail(ErrorCode::Denied));
        }
        let now = now_ms()?;
        if let Some(child) = state.child.take() {
            if now >= child.deadline {
                return Err(fail(ErrorCode::Timeout));
            }
            let event: Value =
                serde_json::from_slice(input).map_err(|_| fail(ErrorCode::Incompatible))?;
            if event["type"] != "child-completed" || event["child"] != child.execution {
                return Err(fail(ErrorCode::Denied));
            }
            if event["status"] != "completed" {
                return Err(fail(ErrorCode::Unavailable));
            }
            let bytes = event["output_json"]
                .as_str()
                .ok_or_else(|| fail(ErrorCode::Incompatible))?;
            bind_output(&f, output, &mut state.vars, bytes.as_bytes())?;
        } else {
            let arguments =
                project(mapping, &state.vars).ok_or_else(|| fail(ErrorCode::InvalidInput))?;
            let bytes = serde_json::to_vec(&arguments).map_err(|_| fail(ErrorCode::Internal))?;
            if bytes.len() > 8192 {
                return Err(fail(ErrorCode::Exhausted));
            }
            let result = fastgentic::execution::delegation::spawn(
                target.clone(),
                contract.clone(),
                bytes,
                policy.scopes.iter().cloned().collect(),
                format!("flow-child-{}", state.step),
            )
            .await;
            let execution = match result {
                StepResult::Completed(bytes) => {
                    String::from_utf8(bytes).map_err(|_| fail(ErrorCode::Incompatible))?
                }
                StepResult::Failed(_) => return Err(result),
                _ => return Err(fail(ErrorCode::Incompatible)),
            };
            let subscription = format!("child:{execution}");
            let deadline = now.saturating_add(policy.timeout_ms);
            state.child = Some(ChildWait {
                execution,
                deadline,
            });
            return wait(&state, subscription, deadline);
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
