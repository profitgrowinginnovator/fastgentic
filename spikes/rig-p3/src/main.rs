//! Compatibility probe only: this does not claim a qualified model provider.
wit_bindgen::generate!({path:"../../wit/runtime",world:"application-component"});
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};

struct Probe;
impl exports::fastgentic::runtime::application::Guest for Probe {
    fn describe() -> Vec<u8> {
        br#"{"qualification":"rig-p3-compatibility","production":false}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        Self::describe()
    }
    async fn step(_: Context, input: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        let Ok(prompt) = std::str::from_utf8(&input) else {
            return StepResult::Failed(Failure {
                code: ErrorCode::Incompatible,
                retryable: false,
            });
        };
        let request = rig_core::completion::CompletionRequest::new(prompt);
        match rig_core::serde_json::to_vec(&request) {
            Ok(bytes) => StepResult::Completed(bytes),
            Err(_) => StepResult::Failed(Failure {
                code: ErrorCode::Incompatible,
                retryable: false,
            }),
        }
    }
}
export!(Probe);
fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let request = rig_core::completion::CompletionRequest::new("compatibility probe");
        println!("{}", rig_core::serde_json::to_string(&request).unwrap());
        #[cfg(feature = "http-tls")]
        let _model = rig_core::providers::openai::OpenAI::new("test-only-not-a-secret")
            .chat("fixture-model");
    }
}
