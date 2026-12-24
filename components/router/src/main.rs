wit_bindgen::generate!({path:"wit",world:"route",generate_all});
use fastgentic::{
    definition::data,
    runtime::types::{Context, ErrorCode, Failure, StepResult},
};
use std::collections::BTreeMap;
struct Router;
#[path = "../../application_description.rs"]
mod application_description;
impl exports::fastgentic::runtime::application::Guest for Router {
    fn describe() -> Vec<u8> {
        application_description::describe(
            br#"{"abi":"0.1.0","routing":"capability"}"#,
            &Self::export_definition(),
        )
    }
    fn export_definition() -> Vec<u8> {
        data::get()
    }
    async fn step(ctx: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
        let routes = serde_json::from_slice::<BTreeMap<String, bool>>(&data::get_lowered());
        match routes.as_ref().ok().and_then(|m| m.get(&ctx.capability)) {
            Some(true) => left::step(ctx, input, checkpoint).await,
            Some(false) => right::step(ctx, input, checkpoint).await,
            None => StepResult::Failed(Failure {
                code: ErrorCode::Incompatible,
                retryable: false,
            }),
        }
    }
}
export!(Router);
fn main() {}
