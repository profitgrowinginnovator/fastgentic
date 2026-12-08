wit_bindgen::generate!({path:"wit",world:"capability",generate_all});
use fastgentic::runtime::types::{Context, StepResult};
struct Guest;
const IMPLEMENTATION: &str = match option_env!("FASTGENTIC_FIXTURE_ID") {
    Some(s) => s,
    None => "unassigned",
};
impl exports::fastgentic::runtime::application::Guest for Guest {
    fn describe() -> Vec<u8> {
        IMPLEMENTATION.as_bytes().to_vec()
    }
    fn export_definition() -> Vec<u8> {
        fastgentic::definition::data::get()
    }
    async fn step(_: Context, _: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        StepResult::Completed(format!(r#"{{"implementation":"{IMPLEMENTATION}"}}"#).into_bytes())
    }
}
export!(Guest);
fn main() {}
