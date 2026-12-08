wit_bindgen::generate!({path:"wit",world:"route",generate_all});
use fastgentic::{definition::data, runtime::types::{Context, ErrorCode, Failure, StepResult}};
use std::collections::BTreeSet;
struct Router;
impl exports::fastgentic::runtime::application::Guest for Router {
    fn describe() -> Vec<u8> { br#"{"probe":"four-way"}"#.to_vec() }
    fn export_definition() -> Vec<u8> { data::get() }
    async fn step(ctx: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
        let definition: serde_json::Value = serde_json::from_slice(&data::get_lowered()).unwrap();
        let caps=definition["capabilities"].as_object().unwrap();
        let kinds:BTreeSet<_>=caps.values().filter_map(|cap| cap["kind"].as_str()).collect();
        let index=caps.get(&ctx.capability).and_then(|c|c["kind"].as_str())
            .and_then(|kind|kinds.iter().position(|k| *k==kind));
        match index {
            Some(0)=>first::step(ctx,input,checkpoint).await,
            Some(1)=>second::step(ctx,input,checkpoint).await,
            Some(2)=>third::step(ctx,input,checkpoint).await,
            Some(3)=>fourth::step(ctx,input,checkpoint).await,
            _=>StepResult::Failed(Failure{code:ErrorCode::Incompatible,retryable:false})
        }
    }
}
export!(Router);
fn main() {}
