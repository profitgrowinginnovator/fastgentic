wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use fastgentic::runtime::types::{Context, StepResult};
struct Application;
impl exports::fastgentic::runtime::application::Guest for Application {
    fn describe() -> Vec<u8> {
        b"{}".to_vec()
    }
    fn export_definition() -> Vec<u8> {
        b"{}".to_vec()
    }
    async fn step(_context: Context, input: Vec<u8>, _checkpoint: Option<Vec<u8>>) -> StepResult {
        let mut value: serde_json::Value = serde_json::from_slice(&input).unwrap();
        if value["config"].get("ambient").is_some() {
            // This must trap in the compiler sandbox: no random/clock/OS imports.
            let _ = wasip3::random::random::get_random_bytes(1);
        }
        let prefix = value["config"]["prefix"].as_str().unwrap().to_uppercase();
        value["config"]["prefix"] = serde_json::Value::String(prefix);
        StepResult::Completed(serde_json::to_vec(&value).unwrap())
    }
}
export!(Application);
fn main() {}
