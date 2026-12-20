//! Validate the model-provider response before any selectable tool is dispatched.
pub mod review;
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recommendation {
    pub decision: String,
    pub finding: Option<String>,
    pub tool: String,
}

impl Recommendation {
    pub fn matches_findings(&self, configured: Option<&[String]>) -> bool {
        match (configured, self.finding.as_deref()) {
            (None, None) => true,
            (Some(_), Some("none")) => self.decision == "clear",
            (Some(labels), Some(finding)) => {
                self.decision == "review" && labels.iter().any(|label| label == finding)
            }
            _ => false,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Usage {
    input: u32,
    output: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Assessment {
    model: String,
    tokens: Usage,
    response: Recommendation,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Rejection {
    Invalid,
    Forbidden,
    Budget,
}

pub fn authorize_reply(
    envelope: Value,
    citations: usize,
    max_tools: u8,
    output_tokens: u32,
    max_tokens: u32,
) -> Result<Recommendation, Rejection> {
    let model: Assessment = serde_json::from_value(envelope).map_err(|_| Rejection::Invalid)?;
    let reply = model.response;
    if model.model.len() != 64
        || !model.model.bytes().all(|c| c.is_ascii_hexdigit())
        || !matches!(reply.decision.as_str(), "clear" | "review")
    {
        return Err(Rejection::Invalid);
    }
    let optional_read = match reply.tool.as_str() {
        "none" => 0,
        "read_citation" => 1,
        _ => return Err(Rejection::Forbidden),
    };
    let tokens = model
        .tokens
        .input
        .checked_add(model.tokens.output)
        .ok_or(Rejection::Budget)?;
    if citations > 4
        || citations == 0
        || citations + 1 + optional_read > usize::from(max_tools)
        || model.tokens.input > 1024
        || model.tokens.output > output_tokens
        || tokens > max_tokens
    {
        return Err(Rejection::Budget);
    }
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn envelope() -> Value {
        json!({"model":"0".repeat(64),"tokens":{"input":30,"output":8},
               "response":{"decision":"review","tool":"read_citation"}})
    }
    #[test]
    fn findings_must_match_signed_labels_and_decision() {
        let labels = ["unresolved".to_owned()];
        let mut reply = Recommendation {
            decision: "clear".into(),
            tool: "none".into(),
            finding: None,
        };
        assert!(reply.matches_findings(None));
        assert!(!reply.matches_findings(Some(&labels)));
        reply.finding = Some("unresolved".into());
        assert!(!reply.matches_findings(Some(&labels)));
        reply.decision = "review".into();
        assert!(reply.matches_findings(Some(&labels)));
        reply.finding = Some("unknown".into());
        assert!(!reply.matches_findings(Some(&labels)));
    }
    #[test]
    fn model_can_select_only_a_bounded_read() {
        assert!(authorize_reply(envelope(), 2, 4, 64, 1088).is_ok());
        assert_eq!(
            authorize_reply(envelope(), 2, 3, 64, 1088).unwrap_err(),
            Rejection::Budget
        );
        let mut v = envelope();
        v["response"]["tool"] = json!("pay_invoice");
        assert_eq!(
            authorize_reply(v, 2, 4, 64, 1088).unwrap_err(),
            Rejection::Forbidden
        );
    }
    #[test]
    fn malformed_output_and_excess_tokens_fail_closed() {
        for reply in [
            json!(null),
            json!({"decision":"review"}),
            json!({"decision":"pay","tool":"none"}),
            json!({"decision":"clear","tool":"read_citation","target":"other"}),
        ] {
            let mut v = envelope();
            v["response"] = reply;
            assert_eq!(
                authorize_reply(v, 2, 4, 64, 1088).unwrap_err(),
                Rejection::Invalid
            );
        }
        let mut v = envelope();
        v["tokens"]["output"] = json!(65);
        assert_eq!(
            authorize_reply(v, 2, 4, 64, 1088).unwrap_err(),
            Rejection::Budget
        );
    }
}
