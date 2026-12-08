use super::*;
use fastgentic::execution::delegation;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Research {
    case_id: String,
    task: String,
    original: String,
    revision: u32,
}

pub fn prompt(cfg: &Value, case: &str, original: &str) -> Result<Vec<u8>, ErrorCode> {
    let reference = &cfg["reference"];
    if reference["case_id"] != case || reference["original"] != original {
        return Err(ErrorCode::Denied);
    }
    Ok(json!({"op":"assess","facts":{"note":reference["clause"]},"citations":[{"text":reference["policy"]}],
              "findings":["short_inspection_period"],"policy":"Classify whether the observed inspection clause is shorter than the supplied synthetic policy. This is a synthetic document comparison.",
              "context_tokens":1024,"output_tokens":64,"max_tokens":1088}).to_string().into_bytes())
}

pub async fn command(
    _ctx: &Context,
    cfg: &Value,
    input: &[u8],
    checkpoint: Option<&[u8]>,
) -> Result<StepResult, ErrorCode> {
    let state: Research =
        serde_json::from_slice(checkpoint.unwrap_or(input)).map_err(|_| ErrorCode::InvalidInput)?;
    let (action, effect) = if checkpoint.is_some() {
        let event: Value = serde_json::from_slice(input).map_err(|_| ErrorCode::Incompatible)?;
        if event["type"] != "child-completed" || event["status"] != "completed" {
            return Err(ErrorCode::Unavailable);
        }
        let output: Value = serde_json::from_str(
            event["output_json"]
                .as_str()
                .ok_or(ErrorCode::Incompatible)?,
        )
        .map_err(|_| ErrorCode::Incompatible)?;
        (
            json!({"op":"record_research","case_id":state.case_id,"child":event["child"],"result":output}),
            "attach",
        )
    } else {
        (
            json!({"op":"authorize_research","case_id":state.case_id}),
            "authorize",
        )
    };
    let route = cfg["workforce"].as_str().ok_or(ErrorCode::Incompatible)?;
    let result=host::dispatch(format!("invoke:{route}"),route.into(),cfg["contract"].as_str().ok_or(ErrorCode::Incompatible)?.into(),json!({"task":state.task,"original":state.original,"revision":state.revision,"action":action}).to_string().into_bytes(),effect.into()).await;
    let StepResult::Completed(bytes) = result else {
        return Ok(result);
    };
    if checkpoint.is_some() {
        return Ok(StepResult::Completed(bytes));
    }
    let authorized: Value = serde_json::from_slice(&bytes).map_err(|_| ErrorCode::Incompatible)?;
    if authorized["authorized"] != true {
        return Err(ErrorCode::Denied);
    }
    let reply = delegation::spawn(
        "research-agent".into(),
        "conveyancing.research-agent@1".into(),
        serde_json::to_vec(&state).map_err(|_| ErrorCode::Internal)?,
        [
            "invoke:model",
            "model:assess",
            "invoke:workforce",
            "workforce:verify-claim",
            "fs:workforce",
            cfg["connection"].as_str().ok_or(ErrorCode::Incompatible)?,
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        "research".into(),
    )
    .await;
    let StepResult::Completed(id) = reply else {
        return Ok(reply);
    };
    Ok(StepResult::Waiting(WaitState {
        checkpoint: serde_json::to_vec(&state).map_err(|_| ErrorCode::Internal)?,
        subscription: format!(
            "child:{}",
            String::from_utf8(id).map_err(|_| ErrorCode::Incompatible)?
        ),
        deadline_unix_ms: None,
    }))
}

pub async fn worker(cfg: &Value, input: &[u8]) -> Result<StepResult, ErrorCode> {
    let state: Research = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    let route = cfg["workforce"].as_str().ok_or(ErrorCode::Incompatible)?;
    let proof=host::dispatch(format!("invoke:{route}"),route.into(),cfg["contract"].as_str().ok_or(ErrorCode::Incompatible)?.into(),
        json!({"task":state.task,"revision":state.revision,"original":state.original,"action":{"op":"authorize_research","case_id":state.case_id}}).to_string().into_bytes(),"verify-claim".into()).await;
    let StepResult::Completed(bytes) = proof else {
        return Ok(proof);
    };
    if serde_json::from_slice::<Value>(&bytes).map_err(|_| ErrorCode::Incompatible)?["authorized"]
        != true
    {
        return Err(ErrorCode::Denied);
    }
    Ok(host::dispatch(
        "invoke:model".into(),
        "model".into(),
        "local.model@1".into(),
        prompt(cfg, &state.case_id, &state.original)?,
        "model".into(),
    )
    .await)
}
