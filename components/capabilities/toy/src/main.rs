use serde::Deserialize;
use serde_json::{Value, json};
wit_bindgen::generate!({path:"wit",world:"toy",generate_all});
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    text: String,
}
struct Application;
#[path = "../../../application_description.rs"]
mod application_description;
impl exports::fastgentic::runtime::application::Guest for Application {
    fn describe() -> Vec<u8> {
        application_description::describe(
            br#"{"contract":"example.text@1"}"#,
            &Self::export_definition(),
        )
    }
    fn export_definition() -> Vec<u8> {
        fastgentic::definition::data::get()
    }
    async fn step(context: Context, input: Vec<u8>, _checkpoint: Option<Vec<u8>>) -> StepResult {
        let Ok(input) = serde_json::from_slice::<Input>(&input) else {
            return fail();
        };
        if input.text.chars().count() > 4096 {
            return fail();
        }
        let definition = fastgentic::definition::data::get_lowered();
        let Ok(definition) = serde_json::from_slice::<Value>(&definition) else {
            return fail();
        };
        let Some(prefix) = definition
            .get("capabilities")
            .and_then(|v| v.get(&context.capability))
            .and_then(|v| v.get("config"))
            .and_then(|v| v.get("prefix"))
            .and_then(Value::as_str)
        else {
            return fail();
        };
        let text = format!("{prefix}{}", input.text);
        #[cfg(feature = "uppercase")]
        let text = text.to_uppercase();
        StepResult::Completed(serde_json::to_vec(&json!({"text":text})).unwrap())
    }
}
fn fail() -> StepResult {
    StepResult::Failed(Failure {
        code: ErrorCode::InvalidInput,
        retryable: false,
    })
}
export!(Application);
fn main() {}
