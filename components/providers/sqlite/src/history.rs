// Read-only projection for an authenticated owner in the embedded SDK profile.
use crate::fastgentic::runtime::types::{Context, ErrorCode};
use fastgentic_contracts::execution::{Execution, OutboxEvent};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    op: String,
    #[serde(default)]
    execution: String,
    after: Option<String>,
    child: Option<ChildBinding>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChildBinding {
    parent_route: String,
    target: String,
    contract: String,
}

fn effect_details(
    ctx: &Context,
    target: &str,
    receipt: Option<String>,
) -> serde_json::Map<String, Value> {
    let prefix = format!("observe-field:{target}:");
    let mut fields = serde_json::Map::new();
    let pointers: Vec<_> = ctx
        .scopes
        .iter()
        .filter_map(|s| s.strip_prefix(&prefix))
        .take(16)
        .collect();
    if pointers.is_empty() {
        return fields;
    }
    let Some(result) = receipt
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|wire| serde_json::from_value::<Vec<u8>>(wire.get("completed")?.clone()).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
    else {
        return fields;
    };
    for pointer in pointers {
        if let Some(value) = result.pointer(pointer).filter(|v| {
            v.is_boolean() || v.is_number() || v.as_str().is_some_and(|s| s.len() <= 256)
        }) {
            fields.insert(pointer.to_string(), value.clone());
        }
    }
    fields
}

pub fn observe(ctx: &Context, input: &[u8]) -> Result<Vec<u8>, ErrorCode> {
    let req: Page = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    if !matches!(
        req.op.as_str(),
        "observe"
            | "list_owned"
            | "inspect_graph"
            | "inspect_effects"
            | "inspect_events"
            | "share_reference"
            | "observe_child"
    ) || (req.op == "observe_child") != req.child.is_some()
        || matches!(req.op.as_str(), "list_owned" | "inspect_graph") != req.execution.is_empty()
        || req.execution.len() > 160
        || req.after.as_ref().is_some_and(|id| id.len() > 256)
    {
        return Err(ErrorCode::InvalidInput);
    }
    if !["fs:history", "execution:observe-own"]
        .iter()
        .all(|s| ctx.scopes.iter().any(|v| v == s))
    {
        return Err(ErrorCode::Denied);
    }
    // The host holds the exclusive directory lock across this read-only call.
    // A pending journal must be recovered by the writable store before observation.
    for name in [
        "/data/executions.sqlite-journal",
        "/data/executions.sqlite-wal",
    ] {
        if std::path::Path::new(name)
            .try_exists()
            .map_err(|_| ErrorCode::Unavailable)?
        {
            return Err(ErrorCode::Unavailable);
        }
    }
    let mut db = Connection::open_with_flags(
        "file:/data/executions.sqlite?immutable=1",
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )
    .map_err(|_| ErrorCode::Unavailable)?;
    let tx = db.transaction().map_err(|_| ErrorCode::Unavailable)?;
    let schema: u32 = tx
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(|_| ErrorCode::Unavailable)?;
    if schema != 1 {
        return Err(ErrorCode::Incompatible);
    }
    if req.op == "inspect_graph" {
        let tenant_inspector = ctx.scopes.iter().any(|s| s == "execution:inspect-tenant");
        if !tenant_inspector && !ctx.scopes.iter().any(|s| s == "execution:inspect-own") {
            return Err(ErrorCode::Denied);
        }
        let mut query = tx.prepare("SELECT record FROM executions WHERE tenant=? AND (? OR json_extract(record,'$.actor')=?) AND id>? ORDER BY id LIMIT 17")
            .map_err(|_| ErrorCode::Unavailable)?;
        let rows = query
            .query_map(
                params![
                    ctx.tenant,
                    tenant_inspector,
                    ctx.actor,
                    req.after.unwrap_or_default()
                ],
                |r| r.get::<_, String>(0),
            )
            .map_err(|_| ErrorCode::Unavailable)?;
        let mut nodes = Vec::new();
        for row in rows {
            let node: Execution = serde_json::from_str(&row.map_err(|_| ErrorCode::Unavailable)?)
                .map_err(|_| ErrorCode::Incompatible)?;
            let parent = match node.parent.as_deref() {
                Some(parent) => {
                    let permitted: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM executions WHERE tenant=? AND id=? AND (? OR json_extract(record,'$.actor')=?))",
                        params![ctx.tenant,parent,tenant_inspector,ctx.actor], |r|r.get(0)).map_err(|_|ErrorCode::Unavailable)?;
                    permitted.then_some(parent)
                }
                None => None,
            };
            nodes.push(json!({"id":node.id,"parent":parent,"trace":node.trace_id,
                "application_digest":node.application_digest,"route":node.route,"contract":node.contract,
                "capability":node.capability,"status":node.status,"revision":node.revision,
                "attempt":node.attempt,"checkpoint_present":node.checkpoint_hex.is_some(),
                // Failure is a stored string. Reveal only the known runtime enum codes,
                // never arbitrary operator/provider failure text.
                "error_code":node.failure.as_deref().filter(|code| matches!(*code,
                    "invalid-input" | "denied" | "unavailable" | "conflict" | "timeout" |
                    "unknown-effect" | "incompatible" | "internal" | "cancelled" | "exhausted")),
                "error_retryable":null,
                "deadline":node.deadline,"subscription":node.subscription,"event_cursor":node.event_cursor}));
        }
        let more = nodes.len() > 16;
        nodes.truncate(16);
        return serde_json::to_vec(&json!({"schema_version":1,"nodes":nodes,"more":more}))
            .map_err(|_| ErrorCode::Internal);
    }
    if req.op == "list_owned" {
        let mut query = tx.prepare("SELECT id,json_extract(record,'$.route'),json_extract(record,'$.revision'),json_extract(record,'$.status') FROM executions WHERE tenant=? AND json_extract(record,'$.actor')=? AND id>? ORDER BY id LIMIT 17")
            .map_err(|_| ErrorCode::Unavailable)?;
        let rows = query
            .query_map(
                params![ctx.tenant, ctx.actor, req.after.unwrap_or_default()],
                |row| {
                    Ok(
                        json!({"id":row.get::<_,String>(0)?,"route":row.get::<_,String>(1)?,
                "revision":row.get::<_,i64>(2)?,"status":row.get::<_,String>(3)?}),
                    )
                },
            )
            .map_err(|_| ErrorCode::Unavailable)?;
        let mut executions = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| ErrorCode::Unavailable)?;
        let more = executions.len() > 16;
        executions.truncate(16);
        return serde_json::to_vec(&json!({"executions":executions,"more":more}))
            .map_err(|_| ErrorCode::Internal);
    }
    let raw: String = tx
        .query_row(
            "SELECT record FROM executions WHERE tenant=? AND id=?",
            params![ctx.tenant, req.execution],
            |r| r.get(0),
        )
        .optional()
        .map_err(|_| ErrorCode::Unavailable)?
        .ok_or(ErrorCode::Denied)?;
    let state: Execution = serde_json::from_str(&raw).map_err(|_| ErrorCode::Incompatible)?;
    let tenant_inspector = matches!(req.op.as_str(), "inspect_effects" | "inspect_events")
        && ctx.scopes.iter().any(|s| s == "execution:inspect-tenant");
    if (state.actor != ctx.actor && !tenant_inspector)
        || state.tenant != ctx.tenant
        || state.id != req.execution
    {
        return Err(ErrorCode::Denied);
    }
    if req.op == "inspect_effects" {
        let mut query = tx.prepare("SELECT effect_id,target,state,input_digest,receipt FROM effects WHERE tenant=? AND execution=? AND effect_id>? ORDER BY effect_id LIMIT 33").map_err(|_| ErrorCode::Unavailable)?;
        let rows = query.query_map(params![ctx.tenant,req.execution,req.after.unwrap_or_default()], |r| {
            let target = r.get::<_,String>(1)?;
            let mut effect = json!({"id":r.get::<_,String>(0)?,"target":target,"state":r.get::<_,String>(2)?});
            if ctx.scopes.contains(&format!("observe-input-digest:{target}")) {
                effect["input_digest"] = json!(r.get::<_,String>(3)?);
            }
            let fields = effect_details(ctx,&target,r.get(4)?);
            if !fields.is_empty() { effect["fields"] = Value::Object(fields); }
            Ok(effect)
        }).map_err(|_| ErrorCode::Unavailable)?;
        let mut effects = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| ErrorCode::Unavailable)?;
        let more = effects.len() > 32;
        effects.truncate(32);
        return serde_json::to_vec(
            &json!({"effects":effects,"more":more,"revision":state.revision}),
        )
        .map_err(|_| ErrorCode::Internal);
    }
    if let Some(binding) = req.child {
        let parent = state.parent.as_ref().ok_or(ErrorCode::Denied)?;
        if state.route != binding.target || state.contract != binding.contract {
            return Err(ErrorCode::Denied);
        }
        let matches: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM executions WHERE tenant=? AND id=?
             AND json_extract(record,'$.actor')=? AND json_extract(record,'$.route')=?)",
                params![ctx.tenant, parent, ctx.actor, binding.parent_route],
                |row| row.get(0),
            )
            .map_err(|_| ErrorCode::Unavailable)?;
        if !matches {
            return Err(ErrorCode::Denied);
        }
        return serde_json::to_vec(
            &json!({"execution":state.id,"parent":parent,"status":state.status,
            "subscription":state.subscription,"output_json":state.output_json}),
        )
        .map_err(|_| ErrorCode::Internal);
    }
    if req.op == "share_reference" {
        if !ctx.scopes.iter().any(|s| s == "execution:share-reference") {
            return Err(ErrorCode::Denied);
        }
        return serde_json::to_vec(&json!({"execution":state.id})).map_err(|_| ErrorCode::Internal);
    }
    let after = match req.after.as_deref() {
        None => Some(0_i64),
        Some(event) => tx.query_row("SELECT rowid FROM outbox WHERE tenant=? AND event_id=? AND json_extract(payload,'$.execution')=?",
            params![ctx.tenant,event,req.execution], |r|r.get(0)).optional().map_err(|_| ErrorCode::Unavailable)?,
    };
    let mut query = tx.prepare("SELECT payload FROM outbox WHERE tenant=? AND rowid>? AND json_extract(payload,'$.execution')=? ORDER BY rowid LIMIT 17").map_err(|_| ErrorCode::Unavailable)?;
    let rows = query
        .query_map(
            params![ctx.tenant, after.unwrap_or(i64::MAX), req.execution],
            |r| r.get::<_, String>(0),
        )
        .map_err(|_| ErrorCode::Unavailable)?;
    let mut events = Vec::new();
    for row in rows {
        let event: OutboxEvent = serde_json::from_str(&row.map_err(|_| ErrorCode::Unavailable)?)
            .map_err(|_| ErrorCode::Incompatible)?;
        events.push(json!({"id":event.event_id,"kind":event.kind,"revision":event.revision}));
    }
    let more = events.len() > 16;
    events.truncate(16);
    let cursor = if after.is_none() {
        tx.query_row("SELECT event_id FROM outbox WHERE tenant=? AND json_extract(payload,'$.execution')=? ORDER BY rowid DESC LIMIT 1",params![ctx.tenant,req.execution],|r|r.get::<_,String>(0)).optional().map_err(|_|ErrorCode::Unavailable)?
    } else {
        events
            .last()
            .and_then(|e| e["id"].as_str())
            .map(str::to_owned)
            .or(req.after)
    };
    if req.op == "inspect_events" {
        return serde_json::to_vec(&json!({"revision":state.revision,"events":events,
            "cursor":cursor,"more":more,"reset":after.is_none()}))
        .map_err(|_| ErrorCode::Internal);
    }
    serde_json::to_vec(&json!({"snapshot":{"execution":state.id,"revision":state.revision,"status":state.status,"output_json":state.output_json,"failure":state.failure,"subscription":state.subscription},
        "events":events,"cursor":cursor,"more":more,"reset":after.is_none()})).map_err(|_|ErrorCode::Internal)
}
