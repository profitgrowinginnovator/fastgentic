//! Scoped child execution operations shared by the protocol adapters.
use super::*;
use serde_json::{Value, json};

type TaskResult = Result<Value, (i32, &'static str)>;

pub(super) async fn observe(
    ctx: &Context,
    task: &str,
    target: &str,
    contract: &str,
    parent_route: &str,
) -> TaskResult {
    if !ctx.scopes.contains(&format!("delegate:{target}")) {
        return Err((-32001, "Task not found"));
    }
    if !ctx.scopes.iter().any(|s| s == "fs:history") {
        return Err((-32603, "Task observation unavailable"));
    }
    let request = json!({"op":"observe_child","execution":task,"child":{
        "target":target,"contract":contract,"parent_route":parent_route
    }});
    let mut observer = ctx.clone();
    observer.capability = "execution-store".into();
    match state::step(observer, request.to_string().into_bytes(), None).await {
        StepResult::Completed(bytes) => {
            serde_json::from_slice(&bytes).map_err(|_| (-32603, "Invalid observation"))
        }
        StepResult::Failed(f) if matches!(f.code, ErrorCode::Denied) => {
            Err((-32001, "Task not found"))
        }
        _ => Err((-32603, "Task lookup unavailable")),
    }
}

pub(super) async fn cancel(
    ctx: &Context,
    task: &str,
    target: &str,
    contract: &str,
    parent_route: &str,
) -> TaskResult {
    if !ctx.scopes.iter().any(|s| s == "fs:task-control")
        || !ctx.scopes.contains(&format!("cancel:{target}"))
    {
        return Err((-32001, "Task not found"));
    }
    let request =
        json!({"execution":task,"parent_route":parent_route,"target":target,"contract":contract});
    let mut control = ctx.clone();
    control.capability = "execution-store".into();
    match state::step(control, request.to_string().into_bytes(), None).await {
        StepResult::Completed(bytes) => {
            let receipt: Value = serde_json::from_slice(&bytes)
                .map_err(|_| (-32603, "Invalid cancellation receipt"))?;
            if receipt["execution"] != task || receipt["status"] != "cancelled" {
                return Err((-32603, "Invalid cancellation receipt"));
            }
            Ok(receipt)
        }
        StepResult::Failed(f) if matches!(f.code, ErrorCode::Denied) => {
            Err((-32001, "Task not found"))
        }
        StepResult::Failed(f) if matches!(f.code, ErrorCode::Conflict) => {
            Err((-32002, "Task cannot be cancelled"))
        }
        _ => Err((-32603, "Task cancellation unavailable")),
    }
}
