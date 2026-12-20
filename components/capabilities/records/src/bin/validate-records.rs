use fastgentic_records::{flow::Flow, sor::Sor};
use serde_json::Value;
wit_bindgen::generate!({path:"wit",world:"capability",generate_all});
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
struct Validator;
impl exports::fastgentic::runtime::application::Guest for Validator {
    fn describe() -> Vec<u8> {
        br#"{"lowering":"records@1"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        Self::describe()
    }
    async fn step(_: Context, input: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        if let Some(bytes) = validate(&input) {
            StepResult::Completed(bytes)
        } else {
            StepResult::Failed(Failure {
                code: ErrorCode::InvalidInput,
                retryable: false,
            })
        }
    }
}
fn schema(fields: &fastgentic_records::Fields) -> Value {
    use fastgentic_records::Ty;
    use serde_json::json;
    let integer = json!({"type":"integer","minimum":i64::MIN,"maximum":i64::MAX});
    let properties: serde_json::Map<_, _> = fields
        .iter()
        .map(|(name, ty)| {
            (
                name.clone(),
                match ty {
                    Ty::Text => json!({"type":"string","maxLength":4096}),
                    Ty::Integer => integer.clone(),
                    Ty::Boolean => json!({"type":"boolean"}),
                    Ty::Integers => json!({"type":"array","items":integer,"maxItems":128}),
                },
            )
        })
        .collect();
    json!({"type":"object","properties":properties,"required":fields.keys().collect::<Vec<_>>(),"additionalProperties":false})
}
fn validate(input: &[u8]) -> Option<Vec<u8>> {
    let mut v: Value = serde_json::from_slice(input).ok()?;
    let (inputs, outputs) = match v["kind"].as_str()? {
        "fastgentic.flow@1" => {
            let f: Flow = serde_json::from_value(v["config"].clone()).ok()?;
            // Attempt is a top-level effect. Require its route in the signed grant set.
            for step in &f.steps {
                if let fastgentic_records::flow::Action::Attempt { target, .. } = step {
                    let grant = format!("invoke:{target}");
                    if !v["permissions"].as_array()?.iter().any(|s| s == &grant) {
                        return None;
                    }
                }
            }
            if !f.validate() {
                return None;
            }
            (
                f.inputs
                    .into_iter()
                    .map(|name| (name.clone(), f.fields[&name]))
                    .collect(),
                f.outputs
                    .into_iter()
                    .map(|(name, source)| (name, f.fields[&source]))
                    .collect(),
            )
        }
        "fastgentic.sor@1" => {
            if v["config"].get("history").is_some() {
                let plan: fastgentic_records::catalog::Plan =
                    serde_json::from_value(v["config"].clone()).ok()?;
                let contract = plan.contract().ok()?;
                let grants = v["permissions"].as_array()?;
                for scope in [
                    "invoke:sql".to_owned(),
                    "fs:sql".to_owned(),
                    plan.grant().ok()?,
                ] {
                    if !grants.iter().any(|v| v == &scope) {
                        return None;
                    }
                }
                v["input_schema"] = schema(&contract.inputs);
                let row = schema(&contract.outputs);
                v["output_schema"] = if let Some(size) = contract.page {
                    serde_json::json!({"type":"object","properties":{"rows":{"type":"array","items":row,"maxItems":size},"more":{"type":"boolean"}},"required":["rows","more"],"additionalProperties":false})
                } else {
                    row
                };
                return serde_json::to_vec(&v).ok();
            }
            let s: Sor = serde_json::from_value(v["config"].clone()).ok()?;
            if !s.validate() {
                return None;
            }
            if let Some(route) = &s.provider_route {
                let grant = format!("invoke:{route}");
                if !v["permissions"]
                    .as_array()?
                    .iter()
                    .any(|scope| scope.as_str() == Some(grant.as_str()))
                {
                    return None;
                }
            }
            if let Some(page) = s.page {
                v["input_schema"] = schema(&s.inputs);
                v["output_schema"] = serde_json::json!({
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["rows", "next"],
                    "properties": {
                        "rows": {"type": "array", "items": schema(&s.output_types), "maxItems": page.size},
                        "next": {"type": ["integer", "null"],
                            "minimum": -9007199254740991i64, "maximum": 9007199254740991i64}
                    }
                });
                return serde_json::to_vec(&v).ok();
            }
            (s.inputs, s.output_types)
        }
        _ => return None,
    };
    v["input_schema"] = schema(&inputs);
    v["output_schema"] = schema(&outputs);
    serde_json::to_vec(&v).ok()
}
export!(Validator);
fn main() {}
