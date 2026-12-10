use super::*;
use fastgentic::execution::delegation;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Research {
    case_id: String,
    task: String,
    original: String,
    revision: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    topic: Option<String>,
}

fn topic_source<'a>(cfg: &'a Value, topic: &str) -> Result<&'a Value, ErrorCode> {
    let sources = cfg["reference"]["topics"]
        .as_array()
        .ok_or(ErrorCode::Denied)?;
    let mut matched = sources.iter().filter(|s| s["name"].as_str() == Some(topic));
    let source = matched.next().ok_or(ErrorCode::Denied)?;
    if matched.next().is_some() {
        return Err(ErrorCode::Incompatible);
    }
    Ok(source)
}

pub fn prompt(
    cfg: &Value,
    case: &str,
    original: &str,
    topic: Option<&str>,
) -> Result<Vec<u8>, ErrorCode> {
    let reference = &cfg["reference"];
    if reference["case_id"] != case || reference["original"] != original {
        return Err(ErrorCode::Denied);
    }
    if let Some(topic) = topic {
        let source = topic_source(cfg, topic)?;
        return Ok(json!({
            "op":"assess","facts":{"note":source["passage"]},"citations":[{"text":source["reference"]}],
            "findings":[source["finding"]],"policy":source["instruction"],
            "context_tokens":1024,"output_tokens":64,"max_tokens":1088
        }).to_string().into_bytes());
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
    if let Some(topic) = state.topic.as_deref() {
        topic_source(cfg, topic)?;
    }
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
    let result = host::dispatch(
        "invoke:model".into(),
        "model".into(),
        "local.model@1".into(),
        prompt(cfg, &state.case_id, &state.original, state.topic.as_deref())?,
        "model".into(),
    )
    .await;
    if let (Some(topic), StepResult::Completed(bytes)) = (state.topic.as_deref(), &result) {
        let source = topic_source(cfg, topic)?;
        let mut assessment: Value =
            serde_json::from_slice(bytes).map_err(|_| ErrorCode::Incompatible)?;
        let object = assessment.as_object_mut().ok_or(ErrorCode::Incompatible)?;
        object.insert("source".into(), json!({"reference":source["reference"], "passage":source["passage"], "digest":source["digest"]}));
        return Ok(StepResult::Completed(
            serde_json::to_vec(&assessment).map_err(|_| ErrorCode::Internal)?,
        ));
    }
    Ok(result)
}
