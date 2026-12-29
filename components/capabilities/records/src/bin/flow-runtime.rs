use fastgentic_records::{
    flow::{Action, Checkpoint, Flow, call_bytes},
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
                Action::Timer { .. }
                | Action::Attempt { .. }
                | Action::WorkItem { .. }
                | Action::HumanChoice { .. }
                | Action::Call { child: Some(_), .. } => {
                    return Err(fail(ErrorCode::Incompatible));
                }
                Action::Reject => return Err(fail(ErrorCode::InvalidInput)),
                Action::Rules { version, bindings } => {
                    let plan = rules::prepare(
                        *version,
                        bindings,
                        &flow.fields,
                        &vars.keys().cloned().collect(),
                    )
                    .map_err(|_| fail(ErrorCode::Incompatible))?;
                    let joined = plan.evaluate(vars, budget).map_err(|err| {
                        fail(if err == rules::RuleError::Limit {
                            ErrorCode::Exhausted
                        } else {
                            ErrorCode::InvalidInput
                        })
                    })?;
                    vars.extend(joined);
                }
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
                    request,
                    output,
                    child: None,
                } => {
                    let data = call_bytes(input, request.as_deref(), vars)
                        .ok_or_else(|| fail(ErrorCode::InvalidInput))?;
                    let result = host::dispatch(
                        format!("invoke:{target}"),
                        target.clone(),
                        contract.clone(),
                        data,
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
            attempt: None,
            vars,
            waiting_until: None,
            child: None,
            work_read: None,
        }
    };
    let op = f
        .steps
        .get(state.step)
        .ok_or_else(|| fail(ErrorCode::Incompatible))?;
    if let Action::Timer { until } = op {
        let deadline = state
            .vars
            .get(until)
            .and_then(Value::as_u64)
            .ok_or_else(|| fail(ErrorCode::InvalidInput))?;
        if now_ms()? < deadline {
            return wait(&state, "retry".into(), deadline);
        }
    } else if let Action::Attempt {
        target,
        contract,
        input: mapping,
        attempts,
        delay_ms,
        into,
    } = op
    {
        let attempt = state.attempt.take().unwrap_or(1);
        if attempt > 1 {
            let event: Value =
                serde_json::from_slice(input).map_err(|_| fail(ErrorCode::Incompatible))?;
            if event != json!({"type":"timer"}) || attempt > *attempts {
                return Err(fail(ErrorCode::Denied));
            }
        }
        let data = project(mapping, &state.vars).ok_or_else(|| fail(ErrorCode::InvalidInput))?;
        if !data
            .get("idempotency_key")
            .and_then(Value::as_str)
            .is_some_and(identifier)
        {
            return Err(fail(ErrorCode::InvalidInput));
        }
        let result = host::dispatch(
            format!("invoke:{target}"),
            target.clone(),
            contract.clone(),
            serde_json::to_vec(&data).map_err(|_| fail(ErrorCode::Internal))?,
            format!("{}.attempt.{attempt}", state.step),
        )
        .await;
        let StepResult::Completed(bytes) = result else {
            return Err(match result {
                StepResult::Failed(_) => result,
                _ => fail(ErrorCode::Incompatible),
            });
        };
        let receipt: flow::Receipt =
            serde_json::from_slice(&bytes).map_err(|_| fail(ErrorCode::Incompatible))?;
        let applied = receipt.disposition == flow::Disposition::Applied;
        if !applied && attempt < *attempts {
            state.attempt = Some(attempt + 1);
            return wait(&state, "retry".into(), now_ms()?.saturating_add(*delay_ms));
        }
        state.vars.insert(into.clone(), json!(applied));
    } else if let Action::WorkItem {
        target,
        contract,
        policy,
        subject,
        document,
        effect,
        facts,
        into,
    } = op
    {
        // Resume payloads only wake the flow. The authenticated transaction
        // receipt, never a producer-supplied choice, decides the result.
        let policy_digest = policy.digest();
        let task = format!("{}.{}", ctx.execution, state.step);
        let ordinal = state.work_read.unwrap_or(0);
        let proposal = json!({"subject":state.vars[subject],"document":state.vars[document],"effect":state.vars[effect],"facts":project(facts,&state.vars).ok_or_else(||fail(ErrorCode::InvalidInput))?});
        let request = if ordinal == 0 {
            json!({"work":"start","policy":policy,"proposal":proposal,"step":state.step})
        } else {
            json!({"work":"collect","step":state.step,"policy_digest":policy_digest})
        };
        let result = host::dispatch(
            format!("invoke:{target}"),
            target.clone(),
            contract.clone(),
            request.to_string().into_bytes(),
            format!("{}.work.{ordinal}", state.step),
        )
        .await;
        let StepResult::Completed(bytes) = result else {
            return Err(match result {
                StepResult::Failed(_) => result,
                _ => fail(ErrorCode::Incompatible),
            });
        };
        let reply: Value =
            serde_json::from_slice(&bytes).map_err(|_| fail(ErrorCode::Incompatible))?;
        if reply["task"] != task {
            return Err(fail(ErrorCode::Incompatible));
        }
        if reply["outcome"].is_null() {
            if reply["proposal"] != proposal {
                return Err(fail(ErrorCode::Conflict));
            }
            let deadline = reply[if reply["escalated"] == true {
                "expiry"
            } else {
                "due"
            }]
            .as_u64()
            .ok_or_else(|| fail(ErrorCode::Incompatible))?;
            state.work_read = Some(
                ordinal
                    .checked_add(1)
                    .ok_or_else(|| fail(ErrorCode::Exhausted))?,
            );
            // Existing durable timers recover a missed wake-up. Limit the number
            // of reconciliation reads for long-running work.
            let interval = policy.timeout_ms.div_ceil(1024).clamp(5_000, 3_600_000);
            return wait(
                &state,
                policy.subscription.clone(),
                deadline.min(now_ms()?.saturating_add(interval)),
            );
        }
        let receipt: work::Receipt =
            serde_json::from_slice(&bytes).map_err(|_| fail(ErrorCode::Incompatible))?;
        if ordinal == 0
            || !receipt.verify(policy, &task, &ctx.actor)
            || reply["proposal"] != proposal
        {
            return Err(fail(ErrorCode::Conflict));
        }
        let answer = receipt.outcome.as_str();
        match answer {
            "expired" => return Err(fail(ErrorCode::Timeout)),
            "cancelled" => return Err(fail(ErrorCode::Cancelled)),
            key if policy.decisions.contains_key(key) => {
                state.vars.insert(into.clone(), json!(key));
            }
            _ => return Err(fail(ErrorCode::Incompatible)),
        }
        state.work_read = None;
    } else if let Action::HumanChoice {
        when,
        assignee,
        independent,
        subscription,
        choices,
        into,
        note_into,
        timeout_ms,
    } = op
    {
        if when
            .as_ref()
            .is_none_or(|field| state.vars.get(field).and_then(Value::as_bool) == Some(true))
        {
            let assignee = if assignee == "$actor" {
                &ctx.actor
            } else {
                assignee
            };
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
                .and_then(|payload| {
                    let choice = payload.get("choice")?.as_str()?;
                    if !choices.contains(choice)
                        || payload.len() != 1 + usize::from(note_into.is_some())
                    {
                        return None;
                    }
                    let note = if note_into.is_some() {
                        let text = payload.get("note")?.as_str()?;
                        if text.trim().is_empty()
                            || text.len() > 512
                            || text.chars().any(char::is_control)
                        {
                            return None;
                        }
                        Some(text)
                    } else {
                        None
                    };
                    Some((choice, note))
                });
            if let Some((choice, note)) = answer {
                state.vars.insert(into.clone(), json!(choice));
                if let (Some(field), Some(note)) = (note_into, note) {
                    state.vars.insert(field.clone(), json!(note));
                }
                state.waiting_until = None;
            } else {
                return wait(&state, subscription.clone(), deadline);
            }
        }
    } else if let Action::Call {
        target,
        contract,
        input: mapping,
        request,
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
        if let Some(child) = state.child.take() {
            let event: Value =
                serde_json::from_slice(input).map_err(|_| fail(ErrorCode::Incompatible))?;
            if event["type"] == "timer" {
                return Err(fail(ErrorCode::Timeout));
            }
            if event["type"] != "child-completed" || event["child"] != child {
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
            let bytes = call_bytes(mapping, request.as_deref(), &state.vars)
                .ok_or_else(|| fail(ErrorCode::InvalidInput))?;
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
            let deadline = now_ms()?.saturating_add(policy.timeout_ms);
            state.child = Some(execution);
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
#[path = "../../../../application_description.rs"]
mod application_description;
impl exports::fastgentic::runtime::application::Guest for Steps {
    fn describe() -> Vec<u8> {
        application_description::describe(
            br#"{"kind":"fastgentic.flow@1"}"#,
            &Self::export_definition(),
        )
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::task::{Context as TaskContext, Poll, Waker};

    // Drive only the synchronous signed fixture and its guards, without a host.
    fn apply(flow: &Flow, steps: &[Action], vars: &mut Vars) -> bool {
        let mut budget = 256;
        let mut task = block(flow, steps, vars, String::new(), &mut budget);
        match task
            .as_mut()
            .poll(&mut TaskContext::from_waker(Waker::noop()))
        {
            Poll::Ready(result) => result.is_ok(),
            Poll::Pending => panic!("expected local checks before any further effect"),
        }
    }

    fn load(source: &str, name: &str) -> Flow {
        let app: Value = serde_json::from_str(source).unwrap();
        let flow: Flow =
            serde_json::from_value(app["capabilities"][name]["config"].clone()).unwrap();
        assert!(flow.validate());
        flow
    }

    #[test]
    fn missing_or_changed_connector_evidence_stops_before_write() {
        for (peer, flow, input) in [
            (
                load(
                    include_str!("../../../../../examples/network/calendar.json"),
                    "maintenance_window",
                ),
                load(
                    include_str!("../../../../../examples/network/decisions.json"),
                    "confirm_observation",
                ),
                json!({"node":"edge-a"}),
            ),
            (
                load(
                    include_str!("../../../../../examples/travel/disruption.json"),
                    "flight_status",
                ),
                load(
                    include_str!("../../../../../examples/travel/decisions.json"),
                    "confirm_disruption",
                ),
                json!({"flight":"FG101","case_id":"FG101"}),
            ),
        ] {
            assert_eq!(peer.steps.len(), 1);
            let mut values = serde_json::from_value(input).unwrap();
            assert!(apply(&peer, &peer.steps, &mut values));
            let data = project(&peer.outputs, &values).unwrap();
            let Action::Branch { yes, .. } = &flow.steps[0] else {
                panic!()
            };
            let steps = if yes.is_empty() { &flow.steps } else { yes };
            let index = steps
                .iter()
                .position(|a| matches!(a, Action::Call { .. }))
                .unwrap();
            let Action::Call { output, .. } = &steps[index] else {
                panic!()
            };
            let remaining = &steps[index + 1..];
            let count = remaining
                .iter()
                .take_while(|a| matches!(a, Action::Branch { .. }))
                .count();
            let accepts = |content: Value| {
                let mut vars = Vars::new();
                let bytes =
                    serde_json::to_vec(&json!({"isError":false,"structuredContent":content}))
                        .unwrap();
                bind_output(&flow, output, &mut vars, &bytes).is_ok()
                    && apply(&flow, &remaining[..count], &mut vars)
            };
            assert!(accepts(json!(data)));
            for (key, value) in &data {
                let mut altered = json!(data);
                altered.as_object_mut().unwrap().remove(key);
                assert!(!accepts(altered.clone()), "missing {key}");
                altered[key] = match value {
                    Value::Bool(b) => json!(!b),
                    Value::Number(_) => json!(999),
                    _ => json!("untrusted"),
                };
                assert!(!accepts(altered), "changed {key}");
            }
        }
    }
}
