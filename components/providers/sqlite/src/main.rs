#[cfg(feature = "workforce")]
mod assignment;
#[cfg(feature = "execution-history")]
mod history;
#[cfg(feature = "workforce")]
mod review;
#[cfg(feature = "workforce")]
mod sla;
mod sql;
mod store;
#[cfg(feature = "workforce")]
mod work;
#[cfg(feature = "workforce")]
mod workforce;
// Real P3 SQLite provider; the command entrypoint retains its qualification probe.
wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
fn probe() -> rusqlite::Result<serde_json::Value> {
    let mut db = rusqlite::Connection::open("/data/probe.sqlite")?;
    db.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; CREATE TABLE IF NOT EXISTS probe(id INTEGER PRIMARY KEY, value INTEGER NOT NULL);")?;
    let transaction = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    transaction.execute(
        "INSERT INTO probe(id,value) VALUES(1,1) ON CONFLICT(id) DO UPDATE SET value=value+1",
        [],
    )?;
    let value: i64 =
        transaction.query_row("SELECT value FROM probe WHERE id=1", [], |row| row.get(0))?;
    transaction.commit()?;
    Ok(serde_json::json!({"sqlite":rusqlite::version(),"value":value}))
}
struct Application;
impl exports::fastgentic::runtime::application::Guest for Application {
    fn describe() -> Vec<u8> {
        br#"{"contract":"fastgentic.execution-store@1","qualification":true}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        b"{}".to_vec()
    }
    async fn step(context: Context, input: Vec<u8>, _checkpoint: Option<Vec<u8>>) -> StepResult {
        #[cfg(feature = "workforce")]
        if context.capability == "workforce" {
            let fields = serde_json::from_slice::<serde_json::Value>(&input).ok();
            let result = match fields.as_ref() {
                Some(value) if value.get("work").is_some() => work::execute(&context, &input),
                Some(value)
                    if matches!(
                        value.get("op").and_then(serde_json::Value::as_str),
                        Some("list_tasks" | "list_contract_reviews" | "list_peer_reviews")
                    ) && value.as_object().is_some_and(|fields| fields.len() == 1) =>
                {
                    workforce::list(&context, value["op"].as_str().unwrap_or_default())
                }
                Some(value) if value.get("op").is_some() => assignment::execute(&context, &input),
                Some(value) if value.get("action").is_some() => review::execute(&context, &input),
                _ => workforce::claim(&context, &input),
            };
            return match result {
                Ok(bytes) => StepResult::Completed(bytes),
                Err(code) => StepResult::Failed(Failure {
                    code,
                    retryable: false,
                }),
            };
        }
        if context.capability == "sql" {
            return match sql::execute(&context, &input) {
                Ok(data) => StepResult::Completed(data),
                Err(code) => StepResult::Failed(Failure {
                    code,
                    retryable: false,
                }),
            };
        }
        #[cfg(feature = "execution-history")]
        if context.capability == "execution-store"
            && context
                .scopes
                .iter()
                .any(|grant| grant == "fs:task-control")
        {
            return match store::cancel_child(&context, &input) {
                Ok(data) => StepResult::Completed(data),
                Err(code) => StepResult::Failed(Failure {
                    code,
                    retryable: false,
                }),
            };
        }
        #[cfg(feature = "execution-history")]
        if context.capability == "execution-store"
            && context.scopes.iter().any(|grant| grant == "fs:history")
        {
            return match history::observe(&context, &input) {
                Ok(data) => StepResult::Completed(data),
                Err(code) => StepResult::Failed(Failure {
                    code,
                    retryable: false,
                }),
            };
        }
        let request =
            match serde_json::from_slice::<fastgentic_contracts::execution::Request>(&input) {
                Ok(value) => value,
                Err(_) => {
                    return StepResult::Failed(Failure {
                        code: ErrorCode::InvalidInput,
                        retryable: false,
                    });
                }
            };
        match store::execute(&context, request) {
            // Retain the released wire shape for hosts predating ADR-0014.
            Ok(fastgentic_contracts::execution::Response::Health(report)) => StepResult::Completed(
                serde_json::to_vec(&serde_json::json!({"type":"health","value":{"sqlite":report.version,"schema":report.schema}})).unwrap()
            ),
            Ok(value) => StepResult::Completed(serde_json::to_vec(&value).unwrap()),
            Err(code) => StepResult::Failed(Failure {
                code,
                retryable: false,
            }),
        }
    }
}
export!(Application);
fn main() {
    match probe() {
        Ok(value) => println!("{value}"),
        Err(error) => {
            eprintln!("sqlite probe failed: {error:?}");
            std::process::exit(1);
        }
    }
}
