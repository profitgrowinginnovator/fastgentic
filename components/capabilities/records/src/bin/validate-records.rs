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
fn portable_schema(fields: &fastgentic_records::Fields) -> Value {
    let mut result = schema(fields);
    for (name, ty) in fields {
        if *ty == fastgentic_records::Ty::Text {
            // JSON Schema maxLength counts code points. The byte ceiling
            // is also carried explicitly for UTF-8 aware SDKs.
            result["properties"][name] = serde_json::json!({
                "type":"string","maxLength":512,"x-max-utf8-bytes":512,
                "pattern":r"^[^\u0000]*$","description":"Maximum 512 UTF-8 bytes. NUL is forbidden."
            });
        }
    }
    result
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
                if plan.requires_membership()
                    && !grants
                        .iter()
                        .filter_map(Value::as_str)
                        .filter_map(|s| s.strip_prefix("sql:case:"))
                        .any(|h| {
                            h.len() == 64
                                && h.bytes()
                                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
                        })
                {
                    return None;
                }
                for scope in [
                    "invoke:sql".to_owned(),
                    "fs:sql".to_owned(),
                    plan.grant().ok()?,
                ] {
                    if !grants.iter().any(|v| v == &scope) {
                        return None;
                    }
                }
                v["input_schema"] = portable_schema(&contract.inputs);
                if contract.page.is_some() {
                    v["input_schema"]["properties"]["offset"] =
                        serde_json::json!({"type":"integer","minimum":0,"maximum":1000000});
                }
                let row = portable_schema(&contract.outputs);
                v["output_schema"] = if let Some(size) = contract.page {
                    serde_json::json!({"type":"object","properties":{"rows":{"type":"array","items":row,"maxItems":size},"more":{"type":"boolean"}},"required":["rows","more"],"additionalProperties":false})
                } else {
                    row
                };
                if contract.stable {
                    v["input_schema"]["properties"]["snapshot"] = serde_json::json!({
                        "type":"string","maxLength":64,"pattern":"^([0-9a-f]{64})?$",
                        "description":"Start at offset zero with an empty string. Reuse the returned snapshot for all later pages. Restart on conflict."
                    });
                    let output = &mut v["output_schema"];
                    output["properties"]["snapshot"] = serde_json::json!({"type":"string","pattern":"^[0-9a-f]{64}$","maxLength":64});
                    output["properties"]["total"] = serde_json::json!({"type":"integer","minimum":0,"maximum":fastgentic_records::catalog::MAX_STABLE_ROWS});
                    output["properties"]["offset"] =
                        serde_json::json!({"type":"integer","minimum":0,"maximum":1000000});
                    output["properties"]["limit"] = serde_json::json!({"type":"integer","minimum":contract.page?,"maximum":contract.page?});
                    output["required"] =
                        serde_json::json!(["rows", "more", "snapshot", "total", "offset", "limit"]);
                    let page = output.take();
                    *output = serde_json::json!({"oneOf":[page,{
                        "type":"object","properties":{"restart":{"type":"string","enum":["conflict","limit"]}},
                        "required":["restart"],"additionalProperties":false
                    }]});
                }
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn shared_access_needs_membership_in_the_signed_ceiling() {
        let plan = json!({"namespace":"review","history":[{"shared_cases":true,"version":1,"entities":{"item":{"fields":{"state":"text"}}}}],"operation":{"op":"get","entity":"item","projection":{"state":"state"}}});
        let p: fastgentic_records::catalog::Plan = serde_json::from_value(plan.clone()).unwrap();
        let mut input = json!({"kind":"fastgentic.sor@1","config":plan,"permissions":["invoke:sql","fs:sql",p.grant().unwrap()]});
        assert!(validate(&serde_json::to_vec(&input).unwrap()).is_none());
        input["permissions"]
            .as_array_mut()
            .unwrap()
            .push(json!(p.case_grant("first").unwrap()));
        assert!(validate(&serde_json::to_vec(&input).unwrap()).is_some());
    }
    #[test]
    fn portable_limits_only_apply_to_plans() {
        let mut plan: Value = serde_json::from_str(include_str!(
            "../../../../../crates/compiler/tests/records/stock.json"
        ))
        .unwrap();
        plan["operation"] = json!({"op":"list","entity":"item","projection":{"name":"sku"},"size":10,"sort":"id","descending":false,"search":"sku"});
        let p: fastgentic_records::catalog::Plan = serde_json::from_value(plan.clone()).unwrap();
        let input = json!({"kind":"fastgentic.sor@1","config":plan,"permissions":["invoke:sql","fs:sql",p.grant().unwrap()]});
        let validated: Value =
            serde_json::from_slice(&validate(&serde_json::to_vec(&input).unwrap()).unwrap())
                .unwrap();
        let props = &validated["input_schema"]["properties"];
        assert_eq!(
            props["offset"],
            json!({"type":"integer","minimum":0,"maximum":1000000})
        );
        assert_eq!(props["search"]["x-max-utf8-bytes"], 512);
        assert_eq!(
            validated["output_schema"]["properties"]["rows"]["items"]["properties"]["name"]["maxLength"],
            512
        );
        assert_eq!(
            schema(&[("text".into(), fastgentic_records::Ty::Text)].into())["properties"]["text"]["maxLength"],
            4096
        );
    }
}
