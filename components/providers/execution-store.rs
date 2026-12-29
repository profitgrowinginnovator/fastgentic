use crate::fastgentic::runtime::types::{Context, ErrorCode};
use fastgentic_contracts::execution::*;
use serde::de::DeserializeOwned;
use serde_json::Value;
use serde_json::json;
type Result<T> = std::result::Result<T, ErrorCode>;
pub(crate) trait Transaction {
    const WAITING_SQL: &'static str;
    const READY_SQL: &'static str;
    const CONVERSATION: &'static str;
    const OUTBOX_EXECUTION: &'static str;
    fn run(&mut self, sql: &str, params: &[Value]) -> Result<Vec<Vec<Value>>>;
}
macro_rules! params {
    ($($v:expr),* $(,)?) => { &[$(json!($v)),*] };
}
fn rows<T: DeserializeOwned>(
    tx: &mut impl Transaction,
    sql: &str,
    params: &[Value],
) -> Result<Vec<T>> {
    tx.run(sql, params)?
        .into_iter()
        .map(|row| serde_json::from_value(Value::Array(row)).map_err(|_| ErrorCode::Incompatible))
        .collect()
}
fn one<T: DeserializeOwned>(
    tx: &mut impl Transaction,
    sql: &str,
    params: &[Value],
) -> Result<Option<T>> {
    let mut values = rows(tx, sql, params)?;
    if values.len() > 1 {
        return Err(ErrorCode::Incompatible);
    }
    Ok(values.pop())
}
pub(super) fn transitions<T: Transaction>(
    tx: &mut T,
    tenant: &str,
    execution: &str,
    after: Option<String>,
) -> Result<TransitionPage> {
    if after.as_ref().is_some_and(|cursor| cursor.len() > 256) {
        return Err(ErrorCode::InvalidInput);
    }
    let filter = T::OUTBOX_EXECUTION;
    let start = if let Some(cursor) = &after {
        one::<(i64,)>(
            tx,
            &format!("SELECT rowid FROM outbox WHERE tenant=$1 AND {filter}=$2 AND event_id=$3"),
            params![tenant, execution, cursor],
        )?
        .map(|(row,)| row)
    } else {
        Some(0)
    };
    let mut page = TransitionPage {
        execution: execution.into(),
        head_revision: None,
        cursor: after,
        events: Vec::new(),
        more: false,
        reset: start.is_none(),
    };
    if let Some(start) = start {
        let rows: Vec<(String,)> = rows(
            tx,
            &format!(
                "SELECT payload FROM outbox WHERE tenant=$1 AND {filter}=$2 AND rowid>$3 ORDER BY rowid LIMIT 17"
            ),
            params![tenant, execution, start],
        )?;
        page.more = rows.len() > 16;
        for (payload,) in rows.into_iter().take(16) {
            let event: OutboxEvent =
                serde_json::from_str(&payload).map_err(|_| ErrorCode::Incompatible)?;
            page.events.push(Transition {
                id: event.event_id,
                kind: event.kind,
                revision: event.revision,
            });
        }
        if let Some(event) = page.events.last() {
            page.cursor = Some(event.id.clone());
        }
    } else {
        page.cursor = one::<(String,)>(
            tx, &format!("SELECT event_id FROM outbox WHERE tenant=$1 AND {filter}=$2 ORDER BY rowid DESC LIMIT 1"),
            params![tenant, execution],
        )?.map(|(id,)| id);
    }
    Ok(page)
}

fn conversation_page<T: Transaction>(
    tx: &mut T,
    tenant: &str,
    root: &str,
    after: Option<String>,
) -> Result<ConversationPage> {
    let anchor = get(tx, tenant, root)?;
    if anchor.parent.is_some() || anchor.conversation.is_some() {
        return Err(ErrorCode::InvalidInput);
    }
    let filter = T::CONVERSATION;
    let start = match after {
        None => 0,
        Some(after) => one::<(i64,)>(
            tx,
            &format!("SELECT rowid FROM executions WHERE tenant=$1 AND parent IS NULL AND (id=$2 OR {filter}=$2) AND id=$3"),
            params![tenant, root, after],
        )?.ok_or(ErrorCode::InvalidInput)?.0,
    };
    let rows: Vec<(String, Status, u64)> = rows(
        tx,
        &format!(
            "SELECT id,LOWER(status),revision FROM executions WHERE tenant=$1 AND parent IS NULL AND (id=$2 OR {filter}=$2) AND rowid>$3 ORDER BY rowid LIMIT 17"
        ),
        params![tenant, root, start],
    )?;
    Ok(ConversationPage {
        conversation: root.into(),
        more: rows.len() > 16,
        turns: rows
            .into_iter()
            .take(16)
            .map(|(execution, status, revision)| ConversationTurn {
                execution,
                status,
                revision,
            })
            .collect(),
    })
}

fn encode<T: serde::Serialize>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(|_| ErrorCode::InvalidInput)
}
fn id(value: &str) -> Result<()> {
    if value.is_empty() || value.len() > 256 {
        Err(ErrorCode::InvalidInput)
    } else {
        Ok(())
    }
}
fn json_input(value: &str) -> Result<()> {
    if value.len() > 12_000 || serde_json::from_str::<serde_json::Value>(value).is_err() {
        Err(ErrorCode::InvalidInput)
    } else {
        Ok(())
    }
}
fn effect_receipt(value: &str) -> Result<()> {
    // A completed effect encodes bytes as JSON integers. Keep the existing
    // representation and bound the size of both the receipt and its replay.
    if value.len() > 48_000 || serde_json::from_str::<serde_json::Value>(value).is_err() {
        return Err(ErrorCode::InvalidInput);
    }
    let replay = Response::Effect(Effect::Receipt {
        result_json: value.to_owned(),
    });
    if encode(&replay)?.len() > 64_000 {
        return Err(ErrorCode::InvalidInput);
    }
    Ok(())
}
fn checkpoint(value: &Option<String>) -> Result<()> {
    if value.as_ref().is_some_and(|v| {
        v.len() > 16_384 || v.len() % 2 != 0 || !v.bytes().all(|b| b.is_ascii_hexdigit())
    }) {
        Err(ErrorCode::InvalidInput)
    } else {
        Ok(())
    }
}
pub(super) fn lookup(
    tx: &mut impl Transaction,
    tenant: &str,
    key: &str,
) -> Result<Option<Execution>> {
    let found: Option<(String,)> = one(
        tx,
        "SELECT record FROM executions WHERE tenant=$1 AND id=$2",
        params![tenant, key],
    )?;
    found
        .map(|(value,)| serde_json::from_str(&value).map_err(|_| ErrorCode::Incompatible))
        .transpose()
}
fn get(tx: &mut impl Transaction, tenant: &str, key: &str) -> Result<Execution> {
    lookup(tx, tenant, key)?.ok_or(ErrorCode::Unavailable)
}
fn save(tx: &mut impl Transaction, record: &Execution, previous: u64) -> Result<()> {
    let encoded = encode(record)?;
    if encoded.len() > 60_000 {
        return Err(ErrorCode::InvalidInput);
    }
    let changed=tx.run("UPDATE executions SET record=$1,status=$2,revision=$3,fence=$4,parent=$5 WHERE tenant=$6 AND id=$7 AND revision=$8 RETURNING 1",params![encoded,format!("{:?}",record.status),record.revision,record.fence,record.parent,record.tenant,record.id,previous])?;
    if changed.len() != 1 {
        return Err(ErrorCode::Conflict);
    }
    Ok(())
}
// All fields originate in an authenticated execution or a fenced transition.
// Never place request bodies, failure messages, raw actor IDs or receipts here.
pub(crate) fn fingerprint(tenant: &str, domain: &str, value: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    for part in [tenant, domain, value] {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part);
    }
    hex::encode(hash.finalize())
}

fn audit(
    tx: &mut impl Transaction,
    ctx: &Context,
    record: &Execution,
    kind: &str,
    actor: &str,
    target: &str,
) -> Result<()> {
    let tenant = &ctx.tenant;
    if tenant != &record.tenant {
        return Err(ErrorCode::Denied);
    }
    let previous: Option<(u64, String, String)> = one(
        tx,
        "SELECT seq,body,checksum FROM execution_audit WHERE tenant=$1 AND execution=$2 ORDER BY seq DESC LIMIT 1",
        params![tenant, record.id],
    )?;
    let mut seq = 1;
    let mut before = None;
    let mut link = None;
    if let Some((last, body, checksum)) = previous {
        if fingerprint(tenant, "audit", &body) != checksum {
            return Err(ErrorCode::Incompatible);
        }
        let prior: Value = serde_json::from_str(&body).map_err(|_| ErrorCode::Incompatible)?;
        before = Some(
            prior["after"]
                .as_str()
                .ok_or(ErrorCode::Incompatible)?
                .to_owned(),
        );
        seq = last.checked_add(1).ok_or(ErrorCode::Exhausted)?;
        link = Some(checksum);
    }
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| ErrorCode::Unavailable)?
        .as_millis() as u64;
    let tag = |domain: &str, value: &str| fingerprint(tenant, domain, value);
    let handle = tag("execution", &record.id);
    let body = encode(&json!({
        "schema":1,"seq":seq,"at":at,"previous":link,
        "execution":handle,"trace":tag("trace",&record.trace_id),
        "actor":tag("actor",actor),"subject":tag("actor",&record.actor),
        "origin":record.parent.as_deref().map(|id|tag("execution",id)),
        "target":tag("target",target),"decision":kind,"status":record.status,
        "policy":tag("policy",&record.policy_ref),"pin":record.application_digest,
        "before":before,"after":tag("record",&encode(record)?),
        "revision":record.revision,"attempt":record.attempt
    }))?;
    tx.run("INSERT INTO execution_audit(tenant,execution,handle,seq,at_ms,body,checksum) VALUES($1,$2,$3,$4,$5,$6,$7)",
        params![tenant,record.id,handle,seq,at,body,tag("audit",&body)])?;
    Ok(())
}

fn event(tx: &mut impl Transaction, ctx: &Context, record: &Execution, kind: &str) -> Result<()> {
    event_by(tx, ctx, record, kind, &ctx.actor)
}
fn event_by(
    tx: &mut impl Transaction,
    ctx: &Context,
    record: &Execution,
    kind: &str,
    by: &str,
) -> Result<()> {
    let actor = if kind == "created" { &record.actor } else { by };
    audit(tx, ctx, record, kind, actor, &record.route)?;
    let value = OutboxEvent {
        event_id: format!("{}:{}:{kind}", record.id, record.revision),
        execution: record.id.clone(),
        kind: kind.into(),
        revision: record.revision,
        actor: ctx.actor.clone(),
    };
    tx.run(
        "INSERT INTO outbox(tenant,event_id,payload,delivered) VALUES($1,$2,$3,0) ON CONFLICT(tenant,event_id) DO NOTHING",
        params![ctx.tenant, value.event_id, encode(&value)?],
    )?;
    Ok(())
}
fn lease(
    record: &Execution,
    revision: Option<u64>,
    fence: u64,
    owner: &str,
    now: u64,
) -> Result<()> {
    if record.status != Status::Running
        || record.fence != fence
        || record.lease_owner.as_deref() != Some(owner)
        || record.lease_until <= now
        || revision.is_some_and(|v| v != record.revision)
    {
        return Err(ErrorCode::Conflict);
    }
    Ok(())
}
fn cancel_tree(
    tx: &mut impl Transaction,
    ctx: &Context,
    key: &str,
    cancel_root: bool,
) -> Result<()> {
    get(tx, &ctx.tenant, key)?;
    let pending: Vec<(String,)> = rows(
        tx,
        "WITH RECURSIVE children(id) AS (SELECT CAST($1 AS TEXT) UNION SELECT e.id FROM executions e JOIN children c ON e.parent=c.id WHERE e.tenant=$2) SELECT id FROM children LIMIT 65",
        params![key, ctx.tenant],
    )?;
    if pending.len() > 64 {
        return Err(ErrorCode::InvalidInput);
    }
    for (child,) in pending {
        if !cancel_root && child == key {
            continue;
        }
        let mut record = get(tx, &ctx.tenant, &child)?;
        if !record.status.terminal() {
            let previous = record.revision;
            record.revision += 1;
            record.fence += 1;
            record.status = Status::Cancelled;
            record.lease_owner = None;
            record.lease_until = 0;
            record.subscription = None;
            save(tx, &record, previous)?;
            tx.run(
                "DELETE FROM timers WHERE tenant=$1 AND execution=$2",
                params![ctx.tenant, child],
            )?;
            tx.run(
                "UPDATE effects SET state='unknown' WHERE tenant=$1 AND execution=$2 AND state='intent'",
                params![ctx.tenant, child],
            )?;
            event(tx, ctx, &record, "cancelled")?;
            wake_parent(tx, ctx, &record)?;
        }
    }
    Ok(())
}
pub(super) fn cancel_owned(
    tx: &mut impl Transaction,
    ctx: &Context,
    key: &str,
    actor: &str,
    revision: u64,
) -> Result<Execution> {
    let record = get(tx, &ctx.tenant, key)?;
    if record.actor != actor {
        return Err(ErrorCode::Denied);
    }
    if record.revision != revision {
        return Err(ErrorCode::Conflict);
    }
    let mut owner = ctx.clone();
    owner.actor = actor.to_owned();
    cancel_tree(tx, &owner, key, true)?;
    get(tx, &ctx.tenant, key)
}
fn wake_parent(tx: &mut impl Transaction, ctx: &Context, child: &Execution) -> Result<()> {
    if let Some(parent) = &child.parent {
        let mut parent = get(tx, &ctx.tenant, parent)?;
        if parent.status == Status::Waiting
            && parent.subscription == Some(format!("child:{}", child.id))
        {
            let previous = parent.revision;
            parent.revision += 1;
            parent.event_cursor += 1;
            parent.status = Status::Runnable;
            parent.subscription = None;
            parent.next_input_json=json!({"type":"child-completed","child":child.id,"status":child.status,"output_json":child.output_json}).to_string();
            tx.run(
                "DELETE FROM timers WHERE tenant=$1 AND execution=$2",
                params![ctx.tenant, parent.id],
            )?;
            save(tx, &parent, previous)?;
            event(tx, ctx, &parent, "child-ready")?;
        }
    }
    Ok(())
}
pub(crate) fn transition<T: Transaction>(
    tx: &mut T,
    ctx: &Context,
    request: Request,
    version: &str,
    provider: &str,
) -> Result<Response> {
    if !ctx.scopes.iter().any(|s| s == "execution-store.manage") {
        return Err(ErrorCode::Denied);
    }
    id(&ctx.tenant)?;
    let response = match request {
        Request::Health => Response::Health(fastgentic_contracts::health::StoreHealth::available(
            provider.into(),
            version.into(),
            1,
        )),
        Request::Create { .. } | Request::Spawn { .. } => {
            let spec = match request {
                Request::Spawn {
                    mut execution,
                    owner,
                    fence,
                } => {
                    let parent = get(
                        tx,
                        &ctx.tenant,
                        execution.parent.as_deref().ok_or(ErrorCode::InvalidInput)?,
                    )?;
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_err(|_| ErrorCode::Unavailable)?
                        .as_millis() as u64;
                    lease(&parent, None, fence, &owner, now)?;
                    if execution.actor != parent.actor || execution.delegated_scopes.is_none() {
                        return Err(ErrorCode::Denied);
                    }
                    if parent.deadline.is_some_and(|due| due <= now) {
                        return Err(ErrorCode::Timeout);
                    }
                    // The existing atomic cancellation traversal supports trees of at most 64 records.
                    let (full,):(i64,)=one(tx,"WITH RECURSIVE ancestors(id,parent) AS (
                           SELECT id,parent FROM executions WHERE tenant=$1 AND id=$2
                           UNION SELECT e.id,e.parent FROM executions e JOIN ancestors a ON e.id=a.parent WHERE e.tenant=$1
                         ), family(id) AS (
                           SELECT id FROM ancestors WHERE parent IS NULL
                           UNION SELECT e.id FROM executions e JOIN family f ON e.parent=f.id WHERE e.tenant=$1
                         ) SELECT CASE WHEN (SELECT count(*) FROM (SELECT id FROM family LIMIT 64) AS bounded_family)>=64 AND NOT EXISTS(
                           SELECT 1 FROM executions WHERE tenant=$1 AND id=$3) THEN 1 ELSE 0 END",params![ctx.tenant,parent.id,execution.id])?.ok_or(ErrorCode::Incompatible)?;
                    if full != 0 {
                        return Err(ErrorCode::Exhausted);
                    }
                    execution.deadline = parent.deadline;
                    execution.policy_ref = parent.policy_ref;
                    execution.trace_id = parent.trace_id;
                    execution.conversation = None;
                    execution
                }
                Request::Create { execution } => execution,
                _ => unreachable!(),
            };
            for value in [
                &spec.id,
                &spec.route,
                &spec.contract,
                &spec.capability,
                &spec.actor,
                &spec.policy_ref,
            ] {
                id(value)?;
            }
            if spec.state_schema_version != 1
                || spec.trace_id.len() > 128
                || spec.application_digest.len() != 64
                || !spec
                    .application_digest
                    .bytes()
                    .all(|v| v.is_ascii_hexdigit())
                || spec.max_attempts == 0
                || spec.max_attempts > 10
                || spec.retry_delay_ms > 86_400_000
            {
                return Err(ErrorCode::InvalidInput);
            }
            json_input(&spec.input_json)?;
            if let Some(conversation) = &spec.conversation {
                let anchor = get(tx, &ctx.tenant, conversation)?;
                if anchor.id == spec.id
                    || anchor.parent.is_some()
                    || anchor.conversation.is_some()
                    || spec.parent.is_some()
                    || anchor.actor != spec.actor
                    || anchor.route != spec.route
                    || anchor.contract != spec.contract
                    || anchor.capability != spec.capability
                    || anchor.application_digest != spec.application_digest
                    || anchor.policy_ref != spec.policy_ref
                {
                    return Err(ErrorCode::Denied);
                }
            }
            if let Some((stored,)) = one::<(String,)>(
                tx,
                "SELECT record FROM executions WHERE tenant=$1 AND id=$2",
                params![ctx.tenant, spec.id],
            )? {
                let existing: Execution =
                    serde_json::from_str(&stored).map_err(|_| ErrorCode::Incompatible)?;
                if existing.application_digest != spec.application_digest
                    || existing.route != spec.route
                    || existing.input_json != spec.input_json
                    || existing.actor != spec.actor
                    || existing.contract != spec.contract
                    || existing.capability != spec.capability
                    || existing.policy_ref != spec.policy_ref
                    || existing.delegated_scopes != spec.delegated_scopes
                    || existing.parent != spec.parent
                    || existing.conversation != spec.conversation
                    || existing.deadline != spec.deadline
                    || existing.max_attempts != spec.max_attempts
                    || existing.retry_delay_ms != spec.retry_delay_ms
                    || existing.trace_id != spec.trace_id
                {
                    return Err(ErrorCode::Conflict);
                }
                Response::Execution(Box::new(existing))
            } else {
                if let Some(parent) = &spec.parent
                    && get(tx, &ctx.tenant, parent)?.status.terminal()
                {
                    return Err(ErrorCode::Conflict);
                }
                let record = Execution {
                    state_schema_version: 1,
                    trace_id: spec.trace_id,
                    id: spec.id,
                    tenant: ctx.tenant.clone(),
                    application_digest: spec.application_digest,
                    route: spec.route,
                    contract: spec.contract,
                    capability: spec.capability,
                    actor: spec.actor,
                    policy_ref: spec.policy_ref,
                    status: Status::Runnable,
                    revision: 0,
                    checkpoint_hex: None,
                    event_cursor: 0,
                    fence: 0,
                    lease_owner: None,
                    lease_until: 0,
                    deadline: spec.deadline,
                    parent: spec.parent,
                    conversation: spec.conversation,
                    delegated_scopes: spec.delegated_scopes,
                    subscription: None,
                    input_json: spec.input_json.clone(),
                    next_input_json: spec.input_json,
                    output_json: None,
                    failure: None,
                    attempt: 1,
                    max_attempts: spec.max_attempts,
                    retry_delay_ms: spec.retry_delay_ms,
                };
                tx.run("INSERT INTO executions(tenant,id,record,status,revision,fence,parent) VALUES($1,$2,$3,'Runnable',0,0,$4)",params![ctx.tenant,record.id,encode(&record)?,record.parent])?;
                event(tx, ctx, &record, "created")?;
                Response::Execution(Box::new(record))
            }
        }
        Request::Find { id: key } => match lookup(tx, &ctx.tenant, &key)? {
            Some(record) => Response::Execution(Box::new(record)),
            None => Response::Missing {
                id: key,
                tenant: ctx.tenant.clone(),
            },
        },
        Request::Get { id: key } => Response::Execution(Box::new(get(tx, &ctx.tenant, &key)?)),
        Request::Claim {
            id: key,
            revision,
            owner,
            now,
            lease_ms,
        } => {
            id(&owner)?;
            if lease_ms == 0 || lease_ms > 300_000 || now > i64::MAX as u64 - lease_ms {
                return Err(ErrorCode::InvalidInput);
            }
            let mut record = get(tx, &ctx.tenant, &key)?;
            if record.revision != revision
                || !(record.status == Status::Runnable
                    || (record.status == Status::Running && record.lease_until <= now))
            {
                return Err(ErrorCode::Conflict);
            }
            record.revision += 1;
            record.fence += 1;
            record.status = Status::Running;
            record.lease_owner = Some(owner);
            record.lease_until = now + lease_ms;
            save(tx, &record, revision)?;
            event(tx, ctx, &record, "claimed")?;
            Response::Execution(Box::new(record))
        }
        Request::Commit {
            id: key,
            revision,
            fence,
            owner,
            now,
            outcome,
        } => {
            let mut record = get(tx, &ctx.tenant, &key)?;
            lease(&record, Some(revision), fence, &owner, now)?;
            tx.run(
                "DELETE FROM timers WHERE tenant=$1 AND execution=$2",
                params![ctx.tenant, key],
            )?;
            record.revision += 1;
            record.lease_owner = None;
            record.lease_until = 0;
            record.subscription = None;
            let mut timer = None;
            if matches!(outcome, Outcome::Cancelled) {
                cancel_tree(tx, ctx, &key, true)?;
                let response = Response::Execution(Box::new(get(tx, &ctx.tenant, &key)?));
                if encode(&response)?.len() > 64_000 {
                    return Err(ErrorCode::InvalidInput);
                }

                return Ok(response);
            }
            match outcome {
                Outcome::Cancelled => unreachable!(),
                Outcome::Completed { output_json } => {
                    json_input(&output_json)?;
                    record.status = Status::Completed;
                    record.output_json = Some(output_json);
                    record.failure = None;
                }
                Outcome::Failed { code } => {
                    id(&code)?;
                    record.status = Status::Failed;
                    record.failure = Some(code);
                }
                Outcome::Runnable { checkpoint_hex } => {
                    checkpoint(&checkpoint_hex)?;
                    record.checkpoint_hex = checkpoint_hex;
                    record.status = Status::Runnable;
                }
                Outcome::Waiting {
                    checkpoint_hex,
                    subscription,
                    deadline,
                } => {
                    checkpoint(&checkpoint_hex)?;
                    id(&subscription)?;
                    record.checkpoint_hex = checkpoint_hex;
                    record.subscription = Some(subscription);
                    record.status = Status::Waiting;
                    if let Some(due) = deadline {
                        if due > i64::MAX as u64 {
                            return Err(ErrorCode::InvalidInput);
                        }
                        timer = Some((due, json!({"type":"timer"}).to_string()));
                    }
                }
                Outcome::Retry {
                    checkpoint_hex,
                    due,
                } => {
                    checkpoint(&checkpoint_hex)?;
                    if record.attempt >= record.max_attempts || due > i64::MAX as u64 {
                        return Err(ErrorCode::Conflict);
                    }
                    record.attempt += 1;
                    record.checkpoint_hex = checkpoint_hex;
                    record.status = Status::Waiting;
                    record.subscription = Some("retry".into());
                    timer = Some((due, record.next_input_json.clone()));
                }
                Outcome::Reconciliation => {
                    tx.run("UPDATE effects SET state='unknown' WHERE tenant=$1 AND execution=$2 AND state='intent'", params![ctx.tenant,key])?;
                    record.status = Status::Waiting;
                    record.subscription = Some("effects".into());
                    record.failure = Some("unknown-effect".into());
                }
            }
            save(tx, &record, revision)?;
            if let Some((due, payload)) = timer {
                tx.run(
                    "INSERT INTO timers(tenant,execution,due,revision,payload) VALUES($1,$2,$3,$4,$5)",
                    params![ctx.tenant, key, due, record.revision, payload],
                )?;
            }
            event(tx, ctx, &record, "transition")?;
            if record.status == Status::Failed {
                cancel_tree(tx, ctx, &key, false)?;
            }
            if record.status.terminal() {
                wake_parent(tx, ctx, &record)?;
            }
            // A child may complete before its parent finishes committing its wait.
            if record.status == Status::Waiting
                && let Some(child) = record
                    .subscription
                    .as_deref()
                    .and_then(|s| s.strip_prefix("child:"))
            {
                let child = get(tx, &ctx.tenant, child)?;
                if child.parent.as_deref() != Some(&record.id) {
                    return Err(ErrorCode::Denied);
                }
                if child.status.terminal() {
                    wake_parent(tx, ctx, &child)?;
                    record = get(tx, &ctx.tenant, &key)?;
                }
            }
            Response::Execution(Box::new(record))
        }
        Request::Deliver { event: delivery } => {
            for value in [
                &delivery.event_id,
                &delivery.execution,
                &delivery.producer,
                &delivery.subscription,
            ] {
                id(value)?;
            }
            json_input(&delivery.payload_json)?;
            let body = encode(&delivery)?;
            let prior: Option<(String,)> = one(
                tx,
                "SELECT body FROM events WHERE tenant=$1 AND event_id=$2",
                params![ctx.tenant, delivery.event_id],
            )?;
            if let Some((prior,)) = prior {
                if prior != body {
                    return Err(ErrorCode::Conflict);
                }
            } else {
                let mut record = get(tx, &ctx.tenant, &delivery.execution)?;
                if record.status != Status::Waiting
                    || record.revision != delivery.expected_revision
                    || record.subscription.as_deref() != Some(&delivery.subscription)
                {
                    return Err(ErrorCode::Conflict);
                }
                let previous = record.revision;
                record.status = Status::Runnable;
                record.revision += 1;
                record.event_cursor += 1;
                record.subscription = None;
                #[derive(serde::Serialize)]
                struct DeliveryInput<'a> {
                    event_id: &'a str,
                    producer: &'a str,
                    payload: &'a serde_json::value::RawValue,
                }
                record.next_input_json = encode(&DeliveryInput {
                    event_id: &delivery.event_id,
                    producer: &delivery.producer,
                    payload: serde_json::from_str(&delivery.payload_json)
                        .map_err(|_| ErrorCode::InvalidInput)?,
                })?;
                tx.run(
                    "INSERT INTO events(tenant,event_id,body) VALUES($1,$2,$3)",
                    params![ctx.tenant, delivery.event_id, body],
                )?;
                tx.run(
                    "DELETE FROM timers WHERE tenant=$1 AND execution=$2",
                    params![ctx.tenant, record.id],
                )?;
                save(tx, &record, previous)?;
                event_by(tx, ctx, &record, "event-delivered", &delivery.producer)?;
            }
            Response::Execution(Box::new(get(tx, &ctx.tenant, &delivery.execution)?))
        }
        Request::WakeTimers { now } => {
            let pending: Vec<(String, u64, String)> = rows(
                tx,
                "SELECT execution,revision,payload FROM timers WHERE tenant=$1 AND due<=$2 ORDER BY due LIMIT 16",
                params![ctx.tenant, now],
            )?;
            let mut ids = vec![];
            for (key, revision, payload) in pending {
                let mut record = get(tx, &ctx.tenant, &key)?;
                if record.status == Status::Waiting && record.revision == revision {
                    let child = record
                        .subscription
                        .as_deref()
                        .and_then(|subscription| subscription.strip_prefix("child:"))
                        .map(str::to_owned);
                    record.status = Status::Runnable;
                    record.revision += 1;
                    record.event_cursor += 1;
                    record.subscription = None;
                    record.next_input_json = payload;
                    save(tx, &record, revision)?;
                    event(tx, ctx, &record, "timer-ready")?;
                    if let Some(child) = child {
                        let child = get(tx, &ctx.tenant, &child)?;
                        if child.parent.as_deref() != Some(&record.id) {
                            return Err(ErrorCode::Denied);
                        }
                        // The timer's transition wins the join before cancellation can wake it.
                        cancel_tree(tx, ctx, &key, false)?;
                    }
                    ids.push(key.clone());
                }
                tx.run(
                    "DELETE FROM timers WHERE tenant=$1 AND execution=$2",
                    params![ctx.tenant, key],
                )?;
            }
            Response::Ids(ids)
        }
        Request::CancelOwned {
            id: key,
            actor,
            revision,
        } => Response::Execution(Box::new(cancel_owned(tx, ctx, &key, &actor, revision)?)),
        Request::Cancel { id: key } => {
            cancel_tree(tx, ctx, &key, true)?;
            Response::Execution(Box::new(get(tx, &ctx.tenant, &key)?))
        }
        Request::EffectIntent {
            id: key,
            fence,
            owner,
            now,
            effect_id,
            target,
            input_digest,
        } => {
            id(&effect_id)?;
            id(&target)?;
            id(&input_digest)?;
            let record = get(tx, &ctx.tenant, &key)?;
            lease(&record, None, fence, &owner, now)?;
            let prior: Option<(String, String, String, Option<String>)> = one(
                tx,
                "SELECT target,input_digest,state,receipt FROM effects WHERE tenant=$1 AND execution=$2 AND effect_id=$3",
                params![ctx.tenant, key, effect_id],
            )?;
            let disposition = if let Some((previous_target, previous_digest, state, receipt)) =
                prior
            {
                if previous_target != target || previous_digest != input_digest {
                    return Err(ErrorCode::Conflict);
                }
                if state == "receipt" {
                    Effect::Receipt {
                        result_json: receipt.ok_or(ErrorCode::Internal)?,
                    }
                } else {
                    tx.run("UPDATE effects SET state='unknown' WHERE tenant=$1 AND execution=$2 AND effect_id=$3",params![ctx.tenant,key,effect_id])?;
                    event(tx, ctx, &record, "effect-uncertain")?;
                    Effect::Unknown
                }
            } else {
                tx.run("INSERT INTO effects(tenant,execution,effect_id,target,input_digest,state) VALUES($1,$2,$3,$4,$5,'intent')",params![ctx.tenant,key,effect_id,target,input_digest])?;
                audit(tx, ctx, &record, "effect-intent", &ctx.actor, &target)?;
                Effect::New
            };
            Response::Effect(disposition)
        }
        Request::EffectReceipt {
            id: key,
            fence,
            owner,
            now,
            effect_id,
            result_json,
        } => {
            effect_receipt(&result_json)?;
            let record = get(tx, &ctx.tenant, &key)?;
            lease(&record, None, fence, &owner, now)?;
            let changed=tx.run("UPDATE effects SET state='receipt',receipt=$1 WHERE tenant=$2 AND execution=$3 AND effect_id=$4 AND state='intent' RETURNING target",params![result_json,ctx.tenant,key,effect_id])?;
            if changed.len() != 1 {
                return Err(ErrorCode::Conflict);
            }
            let target = changed
                .first()
                .and_then(|r| r.first())
                .and_then(Value::as_str)
                .ok_or(ErrorCode::Internal)?;
            audit(tx, ctx, &record, "effect-receipt", &ctx.actor, target)?;
            Response::Ack
        }
        Request::EffectUnknown { id: key, effect_id } => {
            tx.run("UPDATE effects SET state='unknown' WHERE tenant=$1 AND execution=$2 AND effect_id=$3 AND state='intent'",params![ctx.tenant,key,effect_id])?;
            Response::Ack
        }
        Request::Reconcile {
            id: key,
            effect_id,
            input_digest,
            result_json,
            attestation,
        } => {
            if !ctx.scopes.iter().any(|s| s == "execution.reconcile") {
                return Err(ErrorCode::Denied);
            }
            id(&attestation)?;
            effect_receipt(&result_json)?;
            let changed=tx.run("UPDATE effects SET state='receipt',receipt=$1,resolved_by=$2 WHERE tenant=$3 AND execution=$4 AND effect_id=$5 AND input_digest=$6 AND state='unknown' RETURNING 1",params![result_json,encode(&json!({"actor":ctx.actor,"attestation":attestation}))?,ctx.tenant,key,effect_id,input_digest])?;
            if changed.len() != 1 {
                return Err(ErrorCode::Conflict);
            }
            let mut record = get(tx, &ctx.tenant, &key)?;
            let (unresolved,):(i64,)=one(tx,"SELECT CASE WHEN EXISTS(SELECT 1 FROM effects WHERE tenant=$1 AND execution=$2 AND state!='receipt') THEN 1 ELSE 0 END",params![ctx.tenant,key])?.ok_or(ErrorCode::Incompatible)?;
            if unresolved == 0
                && record.status == Status::Waiting
                && record.subscription.as_deref() == Some("effects")
            {
                let previous = record.revision;
                record.revision += 1;
                record.status = Status::Runnable;
                record.subscription = None;
                record.failure = None;
                save(tx, &record, previous)?;
            }
            event(tx, ctx, &record, "effect-reconciled")?;
            Response::Execution(Box::new(record))
        }
        Request::PendingEffects { id: key } => {
            get(tx, &ctx.tenant, &key)?;
            let values: Vec<(String, String, String, String)> = rows(
                tx,
                "SELECT effect_id,target,input_digest,state FROM effects WHERE tenant=$1 AND execution=$2 AND state!='receipt' ORDER BY rowid LIMIT 16",
                params![ctx.tenant, key],
            )?;
            Response::PendingEffects(
                values
                    .into_iter()
                    .map(|(effect_id, target, input_digest, state)| PendingEffect {
                        effect_id,
                        target,
                        input_digest,
                        state,
                    })
                    .collect(),
            )
        }
        Request::Conversation { id, after } => {
            Response::Conversation(conversation_page(tx, &ctx.tenant, &id, after)?)
        }
        Request::Transitions { id: key, after } => {
            let record = get(tx, &ctx.tenant, &key)?;
            let mut page = transitions(tx, &ctx.tenant, &key, after)?;
            page.head_revision = Some(record.revision);
            Response::Transitions(page)
        }
        Request::Outbox { limit } => {
            if !(1..=16).contains(&limit) {
                return Err(ErrorCode::InvalidInput);
            }
            let values: Vec<(String,)> = rows(
                tx,
                "SELECT payload FROM outbox WHERE tenant=$1 AND delivered=0 ORDER BY rowid LIMIT $2",
                params![ctx.tenant, limit],
            )?;
            Response::Outbox(
                values
                    .iter()
                    .map(|v| serde_json::from_str(&v.0).map_err(|_| ErrorCode::Internal))
                    .collect::<Result<_>>()?,
            )
        }
        Request::Ack { event_id } => {
            let changed = tx.run(
                "UPDATE outbox SET delivered=1 WHERE tenant=$1 AND event_id=$2 RETURNING 1",
                params![ctx.tenant, event_id],
            )?;
            if changed.is_empty() {
                return Err(ErrorCode::Unavailable);
            }
            Response::Ack
        }
        Request::Waiting {
            route,
            subscription,
        } => {
            id(&route)?;
            id(&subscription)?;
            let found: Vec<(String,)> =
                rows(tx, T::WAITING_SQL, params![ctx.tenant, route, subscription])?;
            if found.len() > 24 {
                return Err(ErrorCode::Exhausted);
            }
            Response::Ids(found.into_iter().map(|(id,)| id).collect())
        }
        Request::Ready { now, limit } => {
            if !(1..=16).contains(&limit) {
                return Err(ErrorCode::InvalidInput);
            }
            let values: Vec<(String,)> = rows(tx, T::READY_SQL, params![ctx.tenant, now, limit])?;
            Response::Ids(values.into_iter().map(|(id,)| id).collect())
        }
    };
    let encoded = encode(&response)?;
    if encoded.len() > 64_000 {
        return Err(ErrorCode::InvalidInput);
    }

    Ok(response)
}
