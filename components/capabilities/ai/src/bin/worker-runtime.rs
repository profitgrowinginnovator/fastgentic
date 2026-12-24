//! One application capability supports typed Rig tools and cited assessments.
include!("../guest.rs");
include!("../viewer.rs");
#[path = "../assessment.rs"]
mod assessment;
mod tools {
    use super::fastgentic;
    include!("../tools.rs");
    async fn load_policy(ctx: &Context, _: &State) -> Result<(Value, Option<Source>), ErrorCode> {
        let value: Value = super::config(ctx).map_err(|_| ErrorCode::Incompatible)?;
        validate_tool_bindings(&value)?;
        Ok((value, None))
    }

    // Only the legacy, separately pinned config-backed guest supports
    // constant proposals. New applications bind typed arguments explicitly.
    fn validate_tool_bindings(value: &Value) -> Result<(), ErrorCode> {
        let policy: Policy =
            serde_json::from_value(value.clone()).map_err(|_| ErrorCode::Incompatible)?;
        if policy.tools.values().any(|tool| {
            tool.parameters.is_empty()
                || tool
                    .arguments
                    .as_object()
                    .is_none_or(|fixed| !fixed.is_empty())
        }) {
            return Err(ErrorCode::InvalidInput);
        }
        Ok(())
    }

    #[test]
    fn application_workers_require_typed_arguments() {
        let app: Value = serde_json::from_str(include_str!(
            "../../../../../examples/workers/application.json"
        ))
        .unwrap();
        let mut policy = app["capabilities"]["analyst"]["config"].clone();
        assert!(validate_tool_bindings(&policy).is_ok());
        policy["tools"]["stock"]["arguments"] = json!({"query":"fixed"});
        assert!(validate_tool_bindings(&policy).is_err());
        policy["tools"]["stock"]["arguments"] = json!({});
        policy["tools"]["stock"]["parameters"] = json!({});
        assert!(validate_tool_bindings(&policy).is_err());
    }
}
struct Worker;
#[path = "../../../../application_description.rs"]
mod application_description;
impl exports::fastgentic::runtime::application::Guest for Worker {
    fn describe() -> Vec<u8> {
        application_description::describe(
            br#"{"kind":"fastgentic.worker@1"}"#,
            &Self::export_definition(),
        )
    }
    fn export_definition() -> Vec<u8> {
        definition()
    }
    async fn step(ctx: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
        let Ok(policy) = config::<Value>(&ctx) else {
            return failure(ErrorCode::Incompatible);
        };
        if policy.get("assessment").is_some() {
            assessment::run(ctx, &input, checkpoint)
                .await
                .unwrap_or_else(|e| e)
        } else {
            tools::step(ctx, input, checkpoint).await
        }
    }
}
export!(Worker);
fn main() {}
