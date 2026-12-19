//! Durable task tools for signed profiles. Standard MCP tools/call carries
//! these operations without negotiating the experimental MCP Tasks extension.
use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Binding {
    target: String,
    contract: String,
    parent_route: String,
    operation: Operation,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Operation {
    Read,
    Cancel,
}

impl Binding {
    pub(super) async fn call(&self, ctx: &Context, input: &Value) -> RpcResult {
        if !ctx.scopes.contains(&format!("delegate:{}", self.target)) {
            return Err((-32001, "Task not found"));
        }
        let task = input
            .get("task_id")
            .and_then(Value::as_str)
            .filter(|task| !task.is_empty() && task.len() <= 128)
            .ok_or((-32602, "Invalid task reference"))?;
        if input.as_object().is_none_or(|args| args.len() != 1) {
            return Err((-32602, "Invalid arguments"));
        }
        let result = match self.operation {
            Operation::Read => {
                crate::durable_tasks::observe(
                    ctx,
                    task,
                    &self.target,
                    &self.contract,
                    &self.parent_route,
                )
                .await?
            }
            Operation::Cancel => {
                crate::durable_tasks::cancel(
                    ctx,
                    task,
                    &self.target,
                    &self.contract,
                    &self.parent_route,
                )
                .await?
            }
        };
        if result["execution"] != task {
            return Err((-32603, "Invalid task receipt"));
        }
        let mut output = json!({"task_id":task,"status":result["status"]});
        if result["status"] == "completed" {
            let data = result["output_json"]
                .as_str()
                .ok_or((-32603, "Invalid task result"))?;
            output["output"] =
                serde_json::from_str(data).map_err(|_| (-32603, "Invalid task result"))?;
        }
        Ok(output)
    }
}
