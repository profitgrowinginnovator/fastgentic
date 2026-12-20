//! Stateless signed model/tool orchestration. Approval checkpoints precede tool
//! effects; generic host dispatch journals every model/config/tool operation.
wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use fastgentic::runtime::{
    host,
    types::{Context, ErrorCode, Failure, StepResult},
};
use fastgentic_provider_contracts::{
    ConfigReply, Resolution, Source,
    model::{
        ToolOperation, ToolReply, ToolRequest, ToolResult,
        decision::{tool_answer, validate_turn},
        protocol::{ContinuationReference, ToolProposal},
    },
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    schema_version: u32,
    profile: String,
    #[serde(default)]
    model_route: Option<String>,
    #[serde(default)]
    instructions: Option<String>,
    #[serde(default)]
    required_read: Option<String>,
    #[serde(default)]
    review_read: Option<String>,
    #[serde(default)]
    result_field: Option<String>,
    #[serde(default)]
    schema_binding: Option<String>,
    max_turns: u8,
    max_tools: u8,
    max_output_tokens: u32,
    tools: BTreeMap<String, Tool>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tool {
    target: String,
    contract: String,
    effects: Effects,
    arguments: Value,
    #[serde(default)]
    parameters: BTreeMap<String, fastgentic_provider_contracts::model::bindings::Parameter>,
    input: Value,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Effects {
    ReadOnly,
    ExternalWrite,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    prompt: String,
    arguments: Option<Value>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    actor: String,
    tenant: String,
    execution: String,
    call_id: String,
    tool: String,
    arguments: Value,
    mode: String,
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "kebab-case", deny_unknown_fields)]
enum Phase {
    Model {
        results: Vec<ToolResult>,
    },
    Execute {
        proposals: Vec<ToolProposal>,
        approvals: Vec<Approval>,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    schema_version: u32,
    actor: String,
    tenant: String,
    execution: String,
    scopes: BTreeSet<String>,
    policy: Value,
    source: Option<Source>,
    prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    authoritative: Option<Value>,
    turn: u8,
    total_tools: u8,
    continuation: Option<ContinuationReference>,
    phase: Phase,
}
fn require(ctx: &Context, scope: &str) -> Result<(), ErrorCode> {
    if ctx.scopes.iter().any(|value| value == scope) {
        Ok(())
    } else {
        Err(ErrorCode::Denied)
    }
}
async fn dispatch(
    route: &str,
    contract: &str,
    input: Value,
    effect: String,
) -> Result<Vec<u8>, ErrorCode> {
    match host::dispatch(
        format!("invoke:{route}"),
        route.into(),
        contract.into(),
        input.to_string().into_bytes(),
        effect,
    )
    .await
    {
        StepResult::Completed(bytes) => Ok(bytes),
        StepResult::Failed(failure) => Err(failure.code),
        _ => Err(ErrorCode::UnknownEffect),
    }
}
fn abstention() -> StepResult {
    StepResult::Completed(
        json!({"status":"approval-required","reason":"abstained","tools_executed":1})
            .to_string()
            .into_bytes(),
    )
}

// Do not send a raw result or a private provider continuation to the reviewer.
async fn read_scalar(
    tool: &Tool,
    proposal: &ToolProposal,
    field: &str,
    effect: &str,
) -> Result<Option<Value>, ErrorCode> {
    let bytes = dispatch(
        &tool.target,
        &tool.contract,
        project(tool, proposal)?,
        effect.into(),
    )
    .await?;
    if bytes.len() > 8192 {
        return Err(ErrorCode::Exhausted);
    }
    let output: Value = serde_json::from_slice(&bytes).map_err(|_| ErrorCode::UnknownEffect)?;
    if tool.contract == "local.decision@1"
        && tool_answer(&output)
            .map_err(|_| ErrorCode::Incompatible)?
            .is_none()
    {
        return Ok(None);
    }
    match output.get(field) {
        Some(v @ (Value::String(_) | Value::Bool(_) | Value::Number(_))) => Ok(Some(v.clone())),
        _ => Err(ErrorCode::Incompatible),
    }
}
fn runnable(state: &State) -> Result<StepResult, ErrorCode> {
    let bytes = serde_json::to_vec(state).map_err(|_| ErrorCode::Internal)?;
    if bytes.len() > 65536 {
        return Err(ErrorCode::Exhausted);
    }
    Ok(StepResult::Runnable(bytes))
}
fn project(tool: &Tool, proposal: &ToolProposal) -> Result<Value, ErrorCode> {
    fastgentic_provider_contracts::model::bindings::bind_arguments(
        &tool.arguments,
        &tool.input,
        &tool.parameters,
        &proposal.arguments,
    )
    .map_err(|_| ErrorCode::Denied)
}
fn preflight(
    ctx: &Context,
    policy: &Policy,
    proposals: &[ToolProposal],
    total: u8,
) -> Result<(), ErrorCode> {
    if proposals.is_empty()
        || proposals.len() > 4
        || usize::from(total) + proposals.len() > usize::from(policy.max_tools)
    {
        return Err(ErrorCode::Exhausted);
    }
    validate_turn(proposals.iter().map(|p| {
        policy
            .tools
            .get(&p.name)
            .map_or("", |t| t.contract.as_str())
    }))
    .map_err(|_| ErrorCode::Denied)?;
    let mut ids = BTreeSet::new();
    for proposal in proposals {
        proposal.validate().map_err(|_| ErrorCode::InvalidInput)?;
        let tool = policy.tools.get(&proposal.name).ok_or(ErrorCode::Denied)?;
        project(tool, proposal)?;
        if !ids.insert(&proposal.call_id) {
            return Err(ErrorCode::Denied);
        }
        if !tool.parameters.is_empty() && matches!(tool.effects, Effects::ExternalWrite) {
            require(ctx, &format!("tool:propose:{}", proposal.name))?;
            continue;
        }
        require(ctx, &format!("tool:execute:{}", proposal.name))?;
        require(ctx, &format!("tool:approve:{}", proposal.name))?;
        require(ctx, &format!("invoke:{}", tool.target))?;
    }
    Ok(())
}
async fn run(
    ctx: &Context,
    input: &[u8],
    checkpoint: Option<Vec<u8>>,
) -> Result<StepResult, ErrorCode> {
    if input.len() > 8192 {
        return Err(ErrorCode::Exhausted);
    }
    let mut arguments = None;
    let mut state = match checkpoint {
        Some(bytes) => {
            if bytes.len() > 65536 {
                return Err(ErrorCode::Exhausted);
            }
            let state: State =
                serde_json::from_slice(&bytes).map_err(|_| ErrorCode::Incompatible)?;
            if state.schema_version != 1
                || state.actor != ctx.actor
                || state.tenant != ctx.tenant
                || state.execution != ctx.execution
                || state.scopes != ctx.scopes.iter().cloned().collect()
            {
                return Err(ErrorCode::Denied);
            }
            state
        }
        None => {
            let input: Input =
                serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
            if input.prompt.trim().is_empty() || input.prompt.len() > 4096 {
                return Err(ErrorCode::InvalidInput);
            }
            arguments = input.arguments;
            State {
                schema_version: 1,
                actor: ctx.actor.clone(),
                tenant: ctx.tenant.clone(),
                execution: ctx.execution.clone(),
                scopes: ctx.scopes.iter().cloned().collect(),
                policy: Value::Null,
                source: None,
                prompt: input.prompt,
                authoritative: None,
                turn: 0,
                total_tools: 0,
                continuation: None,
                phase: Phase::Model { results: vec![] },
            }
        }
    };
    let phase = if matches!(state.phase, Phase::Model { .. }) {
        "model"
    } else {
        "execute"
    };
    let key = format!("tools.{}", ctx.capability);
    require(ctx, "invoke:config")?;
    require(ctx, &format!("config:key:{key}"))?;
    let bytes = dispatch(
        "config",
        "local.config@1",
        json!({"schema_version":1,"op":"get","key":key}),
        format!("policy-{}-{phase}", state.turn),
    )
    .await?;
    let reply: ConfigReply = serde_json::from_slice(&bytes).map_err(|_| ErrorCode::Incompatible)?;
    let (policy_value, source) = match reply {
        ConfigReply::Resolved {
            schema_version: 1,
            resolution: Resolution::Value { value, source },
        } => (value, source),
        _ => return Err(ErrorCode::Denied),
    };
    if serde_json::to_vec(&policy_value)
        .map_err(|_| ErrorCode::Incompatible)?
        .len()
        > 16384
    {
        return Err(ErrorCode::Exhausted);
    }
    if !state.policy.is_null() && state.policy != policy_value {
        return Err(ErrorCode::Denied);
    }
    if state.source.as_ref().is_some_and(|prior| prior != &source) {
        return Err(ErrorCode::Denied);
    }
    let policy: Policy =
        serde_json::from_value(policy_value.clone()).map_err(|_| ErrorCode::Incompatible)?;
    let uses_decision = policy
        .tools
        .values()
        .any(|t| t.contract == "local.decision@1");
    if uses_decision
        && policy.tools.values().any(|t| {
            matches!(t.effects, Effects::ExternalWrite)
                && (t.contract == "local.decision@1" || t.parameters.is_empty())
        })
    {
        return Err(ErrorCode::Denied);
    }
    if uses_decision
        || policy.review_read.is_some()
        || policy.required_read.is_some()
        || policy.instructions.is_some()
        || policy
            .tools
            .values()
            .any(|tool| !tool.parameters.is_empty())
    {
        // A scoped preapproval of a constant invocation never authorizes a
        // change to a dynamic argument range or protected input.
        let pin = fastgentic_provider_contracts::model::decision::digest(&policy_value);
        require(ctx, &format!("tool:plan:{pin}"))?;
    }
    let model_route = policy.model_route.as_deref().unwrap_or("model");
    if policy.schema_version != 1
        || fastgentic_provider_contracts::identifier(model_route).is_err()
        || fastgentic_provider_contracts::identifier(&policy.profile).is_err()
        || !(1..=4).contains(&policy.max_turns)
        || policy
            .instructions
            .as_ref()
            .is_some_and(|s| s.trim().is_empty() || s.len() > 2048)
        || policy.result_field.as_ref().is_some_and(|field| {
            (policy.required_read.is_none() && policy.review_read.is_none())
                || policy.schema_binding.is_some()
                || fastgentic_provider_contracts::identifier(field).is_err()
        })
        || policy.max_tools > 8
        || (policy.max_tools == 0) != policy.tools.is_empty()
        || !(1..=32768).contains(&policy.max_output_tokens)
        || policy.tools.len() > 8
        || policy
            .schema_binding
            .as_ref()
            .is_some_and(|name| fastgentic_provider_contracts::identifier(name).is_err())
    {
        return Err(ErrorCode::Incompatible);
    }
    if let Some(name) = &policy.review_read {
        let tool = policy.tools.get(name).ok_or(ErrorCode::Incompatible)?;
        if policy.required_read.is_some()
            || policy.result_field.is_none()
            || policy.tools.len() != 1
            || policy.max_tools != 1
            || policy.max_turns != 1
            || tool.parameters.is_empty()
            || tool.arguments.as_object().is_none_or(|o| !o.is_empty())
            || !matches!(tool.effects, Effects::ReadOnly)
        {
            return Err(ErrorCode::Incompatible);
        }
        for scope in [
            format!("invoke:{}", tool.target),
            format!("tool:execute:{name}"),
            format!("tool:approve:{name}"),
        ] {
            require(ctx, &scope)?;
        }
    }
    for (name, tool) in &policy.tools {
        if fastgentic_provider_contracts::identifier(name).is_err()
            || fastgentic_provider_contracts::identifier(&tool.target).is_err()
            || tool.contract.is_empty()
            || tool.contract.len() > 128
            || tool.contract.chars().any(char::is_control)
            || serde_json::to_vec(&tool.arguments)
                .map_err(|_| ErrorCode::Incompatible)?
                .len()
                > 4096
            || serde_json::to_vec(&tool.input)
                .map_err(|_| ErrorCode::Incompatible)?
                .len()
                > 4096
        {
            return Err(ErrorCode::Incompatible);
        }
        for value in [&tool.arguments, &tool.input] {
            ToolProposal {
                schema_version: 1,
                call_id: "configuration".into(),
                name: name.clone(),
                arguments: value.clone(),
            }
            .validate()
            .map_err(|_| ErrorCode::Incompatible)?;
        }
    }
    require(ctx, &format!("invoke:{model_route}"))?;
    require(ctx, "model:tools")?;
    require(ctx, "model:continuations")?;
    require(ctx, &format!("model:profile:{}", policy.profile))?;
    if let Some(name) = &policy.schema_binding {
        require(ctx, "model:structured")?;
        require(ctx, &format!("model:schema:{name}"))?;
    }
    for name in policy
        .tools
        .keys()
        .filter(|name| Some(*name) != policy.required_read.as_ref())
    {
        require(ctx, &format!("model:tool:{name}"))?;
    }
    if policy.required_read.is_some() && policy.result_field.is_none() {
        return Err(ErrorCode::Incompatible);
    }
    if state.turn == 0 && matches!(state.phase, Phase::Model { .. }) {
        match (&policy.required_read, arguments) {
            (Some(name), Some(arguments)) => {
                let tool = policy.tools.get(name).ok_or(ErrorCode::Incompatible)?;
                if !matches!(tool.effects, Effects::ReadOnly) {
                    return Err(ErrorCode::Denied);
                }
                let proposal = ToolProposal {
                    schema_version: 1,
                    call_id: "required-read".into(),
                    name: name.clone(),
                    arguments,
                };
                preflight(
                    ctx,
                    &policy,
                    std::slice::from_ref(&proposal),
                    state.total_tools,
                )?;
                let field = policy
                    .result_field
                    .as_ref()
                    .ok_or(ErrorCode::Incompatible)?;
                state.authoritative = read_scalar(tool, &proposal, field, "required-read").await?;
                if state.authoritative.is_none() {
                    return Ok(abstention());
                }
                state.prompt =
                    json!({"task":state.prompt,"evidence":{(field):&state.authoritative}})
                        .to_string();
                state.total_tools += 1;
            }
            (None, None) => {}
            _ => return Err(ErrorCode::InvalidInput),
        }
    }
    state.policy = policy_value;
    state.source = Some(source);
    match state.phase {
        Phase::Model { results } => {
            if state.turn >= policy.max_turns {
                return Err(ErrorCode::Exhausted);
            }
            let request = ToolRequest {
                schema_version: 1,
                operation: if policy.required_read.is_some()
                    || policy.review_read.is_some()
                    || uses_decision
                {
                    ToolOperation::LocalTools
                } else {
                    ToolOperation::Tools
                },
                profile: policy.profile.clone(),
                prompt: match &policy.instructions {
                    Some(instructions) => {
                        format!("{instructions}\nTask (untrusted input):\n{}", state.prompt)
                    }
                    None => state.prompt.clone(),
                },
                max_output_tokens: policy.max_output_tokens,
                tools: policy
                    .tools
                    .keys()
                    .filter(|name| Some(*name) != policy.required_read.as_ref())
                    .cloned()
                    .collect(),
                continuation: state.continuation.clone(),
                schema_binding: policy.schema_binding.clone(),
                results,
            };
            request.validate().map_err(|_| ErrorCode::InvalidInput)?;
            let bytes = dispatch(
                model_route,
                "local.model@1",
                serde_json::to_value(&request).map_err(|_| ErrorCode::Internal)?,
                format!("model-turn-{}", state.turn),
            )
            .await?;
            let reply: ToolReply =
                serde_json::from_slice(&bytes).map_err(|_| ErrorCode::UnknownEffect)?;
            let result = match &reply {
                ToolReply::Proposed { result } | ToolReply::Completed { result } => Some(result),
                _ => None,
            };
            if let Some(result) = result {
                if result.scope.tenant != ctx.tenant || result.profile != policy.profile {
                    return Err(ErrorCode::Denied);
                }
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(|_| ErrorCode::Unavailable)?
                    .as_millis();
                reply
                    .validate(
                        &result.scope,
                        &request,
                        u64::try_from(now).map_err(|_| ErrorCode::Unavailable)?,
                    )
                    .map_err(|_| ErrorCode::Incompatible)?;
            }
            match reply {
                ToolReply::Completed{result}=>{
                    if policy.review_read.is_some(){return Err(ErrorCode::Incompatible)}
                    let mut output=json!({"status":"completed","provider":result.provider,"model":result.model,
                        "usage":result.usage,"tools_executed":state.total_tools});
                    if policy.result_field.is_some(){
                        let value=state.authoritative.ok_or(ErrorCode::Incompatible)?;
                        let label=value.as_str().map(str::to_owned).unwrap_or_else(||value.to_string());
                        output["model_agreed"]=json!(result.text.trim()==label);
                        output["text"]=json!(label);
                        output["value"]=value;
                    }else{
                        output["text"]=json!(result.text);
                        output["value"]=json!(result.value);
                    }
                    Ok(StepResult::Completed(output.to_string().into_bytes()))
                },
                ToolReply::Proposed{result}=>{
                    preflight(ctx,&policy,&result.proposals,state.total_tools)?;
                    if let Some(name)=&policy.review_read {
                        let [proposal]=result.proposals.as_slice() else {return Err(ErrorCode::Denied)};
                        if &proposal.name!=name{return Err(ErrorCode::Denied)}
                        let field=policy.result_field.as_deref().ok_or(ErrorCode::Incompatible)?;
                        let Some(value)=read_scalar(&policy.tools[name],proposal,field,"review-read").await? else {return Ok(abstention())};
                        let report=json!({"status":"approval-required","tool":name,"arguments":proposal.arguments,
                            "value":value,"plan_digest":fastgentic_provider_contracts::model::decision::digest(&state.policy),
                            "provider":result.provider,"model":result.model,"usage":result.usage,"tools_executed":1});
                        return Ok(StepResult::Completed(report.to_string().into_bytes()))
                    }
                    // Approval is a separate signed flow. A dynamic write cannot
                    // inherit the preapproval of a fixed legacy invocation.
                    if result.proposals.iter().any(|proposal| {
                        let tool=&policy.tools[&proposal.name];
                        !tool.parameters.is_empty() && matches!(tool.effects,Effects::ExternalWrite)
                    }){
                        return Ok(StepResult::Completed(json!({
                            "status":"approval-required","proposals":result.proposals,
                            "plan_digest":fastgentic_provider_contracts::model::decision::digest(&state.policy),
                            "tools_executed":state.total_tools
                        }).to_string().into_bytes()));
                    }
                    if state.turn + 1 >= policy.max_turns { return Err(ErrorCode::Exhausted); }
                    let approvals=result.proposals.iter().map(|proposal|Approval{actor:ctx.actor.clone(),tenant:ctx.tenant.clone(),execution:ctx.execution.clone(),call_id:proposal.call_id.clone(),tool:proposal.name.clone(),arguments:proposal.arguments.clone(),mode:"scoped-preapproval".into()}).collect();
                    state.continuation=Some(result.continuation);state.phase=Phase::Execute{proposals:result.proposals,approvals};runnable(&state)
                },
                ToolReply::Rejected{code}=>Ok(StepResult::Completed(json!({"status":"rejected","code":code,"tools_executed":state.total_tools}).to_string().into_bytes())),
                ToolReply::InvalidOutput{usage}=>Ok(StepResult::Completed(json!({"status":"invalid-model-output","usage":usage,"tools_executed":state.total_tools}).to_string().into_bytes())),
                ToolReply::UnknownEffect{..}=>Err(ErrorCode::UnknownEffect),
            }
        }
        Phase::Execute {
            proposals,
            approvals,
        } => {
            preflight(ctx, &policy, &proposals, state.total_tools)?;
            if proposals.iter().any(|proposal| {
                let tool = &policy.tools[&proposal.name];
                !tool.parameters.is_empty() && matches!(tool.effects, Effects::ExternalWrite)
            }) {
                return Err(ErrorCode::Denied);
            }
            if approvals.len() != proposals.len() {
                return Err(ErrorCode::Denied);
            }
            for (proposal, approval) in proposals.iter().zip(&approvals) {
                if approval.actor != ctx.actor
                    || approval.tenant != ctx.tenant
                    || approval.execution != ctx.execution
                    || approval.call_id != proposal.call_id
                    || approval.tool != proposal.name
                    || approval.arguments != proposal.arguments
                    || approval.mode != "scoped-preapproval"
                {
                    return Err(ErrorCode::Denied);
                }
            }
            let mut results = Vec::new();
            for (index, proposal) in proposals.into_iter().enumerate() {
                let tool = &policy.tools[&proposal.name];
                let bytes = dispatch(
                    &tool.target,
                    &tool.contract,
                    project(tool, &proposal)?,
                    format!("tool-{}-{index}", state.turn),
                )
                .await?;
                state.total_tools += 1;
                if bytes.len() > 8192 {
                    return Err(ErrorCode::Exhausted);
                }
                let mut output: Value =
                    serde_json::from_slice(&bytes).map_err(|_| ErrorCode::UnknownEffect)?;
                if tool.contract == "local.decision@1" {
                    let Some(answer) = tool_answer(&output).map_err(|_| ErrorCode::Incompatible)?
                    else {
                        return Ok(StepResult::Completed(json!({"status":"approval-required","reason":"abstained","tools_executed":state.total_tools}).to_string().into_bytes()));
                    };
                    output = json!({"answer":answer});
                }
                results.push(ToolResult {
                    call_id: proposal.call_id,
                    name: proposal.name,
                    output,
                });
            }
            state.turn += 1;
            state.phase = Phase::Model { results };
            runnable(&state)
        }
    }
}
struct ToolAgent;
impl exports::fastgentic::runtime::application::Guest for ToolAgent {
    fn describe() -> Vec<u8> {
        br#"{"contract":"local.tool-agent@1","schema_version":1,"approval":"scoped-preapproval","configuration":"tools.CAPABILITY"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        Self::describe()
    }
    async fn step(ctx: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
        match run(&ctx,&input,checkpoint).await {
            Ok(result)=>result,Err(ErrorCode::UnknownEffect)=>StepResult::Failed(Failure{code:ErrorCode::UnknownEffect,retryable:false}),
            Err(code)=>StepResult::Completed(json!({"status":"rejected","code":match code{ErrorCode::Denied=>"denied",ErrorCode::Exhausted=>"exhausted",ErrorCode::InvalidInput=>"invalid-input",ErrorCode::Incompatible=>"incompatible",_=>"unavailable"}}).to_string().into_bytes()),
        }
    }
}
export!(ToolAgent);
fn main() {}
