//! Application guest for the synthetic supplier and the recorded travel worker.
wit_bindgen::generate!({path:"wit",world:"capability",generate_all});
use fastgentic::runtime::{
    host,
    types::{Context, ErrorCode, Failure, StepResult},
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Case {
    case_id: String,
}
#[derive(Deserialize)]
struct Offer {
    option: String,
    mode: String,
    arrival: String,
    fare_gbp: u32,
    departure: Option<String>,
    currency: Option<String>,
}

async fn call(
    target: &str,
    contract: &str,
    input: Value,
    effect: &str,
) -> Result<Value, ErrorCode> {
    match host::dispatch(
        format!("invoke:{target}"),
        target.into(),
        contract.into(),
        input.to_string().into_bytes(),
        effect.into(),
    )
    .await
    {
        StepResult::Completed(bytes) => {
            serde_json::from_slice(&bytes).map_err(|_| ErrorCode::Incompatible)
        }
        StepResult::Failed(f) => Err(f.code),
        _ => Err(ErrorCode::Incompatible),
    }
}
async fn tool(name: &str, input: Value) -> Result<Value, ErrorCode> {
    call(
        if name == "book_option" {
            "booking_supplier"
        } else {
            "research_supplier"
        },
        "local.mcp-client@1",
        json!({"method":"tools/call","params":{"name":name,"arguments":input}}),
        name,
    )
    .await
}
fn content(response: &Value) -> Result<&Value, ErrorCode> {
    if response["isError"] == true {
        return Err(ErrorCode::Conflict);
    }
    response
        .get("structuredContent")
        .filter(|v| v.is_object())
        .ok_or(ErrorCode::Incompatible)
}
async fn step(ctx: Context, input: &[u8]) -> Result<Value, ErrorCode> {
    let case: Case = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    if case.case_id.is_empty()
        || case.case_id.len() > 40
        || !case.case_id.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return Err(ErrorCode::InvalidInput);
    }
    let lookup = json!({"case_id":case.case_id});
    let record = call("case_status", "travel.case_status@1", lookup, "case").await?;
    let choice = &record["choice"];
    match ctx.capability.as_str() {
        "reserve" => {
            if record["status"] != "approved"
                || !matches!(choice.as_str(), Some("train-1840" | "flight-1930"))
            {
                return Err(ErrorCode::Denied);
            }
            let reply = tool(
                "book_option",
                json!({"case_id":case.case_id,"option":choice}),
            )
            .await?;
            if reply["isError"] == true {
                if reply["content"].as_array().is_some_and(|items| {
                    items.iter().any(|item| {
                        item["text"]
                            .as_str()
                            .is_some_and(|text| text.ends_with("option no longer available"))
                    })
                }) {
                    return Ok(json!({"booking_status":"booking_failed","reference":""}));
                }
                return Err(ErrorCode::UnknownEffect);
            }
            let receipt = content(&reply)?;
            if receipt["case_id"] != case.case_id
                || receipt["option"] != *choice
                || receipt["reference"] != format!("DEMO-{}", case.case_id)
            {
                return Err(ErrorCode::Incompatible);
            }
            Ok(json!({"booking_status":"booked","reference":receipt["reference"]}))
        }
        "research" => {
            let flight = json!({"flight":record["original_flight"]});
            let status = tool("flight_status", flight.clone()).await?;
            if content(&status)?["status"] != "cancelled" {
                return Err(ErrorCode::Conflict);
            }
            let search = tool("search_alternatives", flight).await?;
            let raw = &content(&search)?["offers"];
            let offers: Vec<Offer> =
                serde_json::from_value(raw.clone()).map_err(|_| ErrorCode::Incompatible)?;
            // The synthetic catalog is part of this signed example. A changed itinerary needs a new decision.
            if offers.len() != 2
                || !offers.iter().any(|v| {
                    v.option == "train-1840"
                        && v.mode == "train"
                        && v.fare_gbp == 145
                        && v.arrival == "21:05"
                })
                || !offers.iter().any(|v| {
                    v.option == "flight-1930"
                        && v.mode == "flight"
                        && v.fare_gbp == 385
                        && v.arrival == "20:50"
                })
            {
                return Err(ErrorCode::Conflict);
            }
            if record["original_flight"] == "FG216"
                && (content(&status)?["origin"] != "Amsterdam"
                    || content(&status)?["destination"] != "London"
                    || offers.iter().any(|v| {
                        v.currency.as_deref() != Some("GBP")
                            || v.departure.as_deref()
                                != Some(if v.mode == "train" { "18:40" } else { "19:30" })
                    }))
            {
                return Err(ErrorCode::Conflict);
            }
            let policy = call(
                "policies",
                "travel.policies@1",
                json!({"op":"search","query":"replacement fare rail manager approval threshold"}),
                "policy",
            )
            .await?;
            let citation = policy["citations"]
                .as_array()
                .and_then(|hits| {
                    hits.iter()
                        .find(|h| h["id"] == "travel-fares" && h["version"] == 1)
                })
                .ok_or(ErrorCode::Incompatible)?;
            if citation["text"] != include_str!("travel-fares.txt").trim() {
                return Err(ErrorCode::Incompatible);
            }
            if record["original_flight"] == "FG216"
                && record["preference"]
                    .as_str()
                    .is_some_and(|s| s.contains("22:00"))
            {
                return Ok(
                    json!({"offers":"[]","policy":citation.to_string(),"recommendation":"",
                    "explanation":"Neither supplier departure meets the 22:00 constraint. A travel specialist must review the case."}),
                );
            }
            let fastest = record["preference"]
                .as_str()
                .ok_or(ErrorCode::Incompatible)?
                .to_lowercase()
                .contains("earliest");
            let best = if fastest {
                offers.iter().min_by_key(|v| &v.arrival)
            } else {
                offers.iter().min_by_key(|v| v.fare_gbp)
            }
            .ok_or(ErrorCode::Incompatible)?;
            Ok(
                json!({"offers":raw.to_string(),"policy":citation.to_string(),"recommendation":best.option,
                "explanation":format!("{} arrives at {} for £{}. {} under TRAVEL-4.2.",best.mode,best.arrival,best.fare_gbp,
                    if best.fare_gbp>250 {"Manager approval required"} else {"Within policy"})}),
            )
        }
        _ => Err(ErrorCode::Denied),
    }
}
struct Supplier;
impl exports::fastgentic::runtime::application::Guest for Supplier {
    fn describe() -> Vec<u8> {
        br#"{"kind":"travel.supplier@1"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        fastgentic::definition::data::get()
    }
    async fn step(ctx: Context, input: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        match step(ctx, &input).await {
            Ok(v) => StepResult::Completed(v.to_string().into_bytes()),
            Err(code) => StepResult::Failed(Failure {
                code,
                retryable: false,
            }),
        }
    }
}
export!(Supplier);
fn main() {}
