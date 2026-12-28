//! Historical Travel policy receipt contract. No listener, worker or database.
use serde_json::{Value, json};
const EMBEDDING_DIGEST: &str = "1b226e2802dbb772b5fc32a58f103ca1804ef7501331012de126ab22f67475ef";

fn policy_citation_matches(value: &Value, policy: &str) -> bool {
    let citation = &value["citation"];
    citation["id"] == "travel-fares"
        && citation["version"] == 1
        && citation["embedding"] == EMBEDDING_DIGEST
        && citation["text"] == policy
}

fn policy_write_completed(value: &Value) -> bool {
    // Infrastructure-only host calls return their contract output directly.
    // They do not return the durable application execution envelope.
    *value == json!({"id":"travel-fares","version":1})
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_index_uses_the_direct_infrastructure_receipt() {
        assert!(policy_write_completed(
            &json!({"id":"travel-fares","version":1})
        ));
        assert!(!policy_write_completed(&json!({"status":"completed"})));
        assert!(!policy_write_completed(&json!({"id":"other","version":1})));
        assert!(!policy_write_completed(
            &json!({"id":"travel-fares","version":2})
        ));
    }

    #[test]
    fn recovered_index_requires_the_original_document_and_model() {
        let good = json!({"citation":{"id":"travel-fares","version":1,
            "embedding":EMBEDDING_DIGEST,"text":include_str!("../examples/travel/approval/travel-fares.txt").trim()}});
        assert!(policy_citation_matches(
            &good,
            include_str!("../examples/travel/approval/travel-fares.txt").trim()
        ));
        for (field, wrong) in [
            ("id", json!("other")),
            ("version", json!(2)),
            ("embedding", json!("a".repeat(64))),
            ("text", json!("changed policy")),
        ] {
            let mut altered = good.clone();
            altered["citation"][field] = wrong;
            assert!(!policy_citation_matches(
                &altered,
                include_str!("../examples/travel/approval/travel-fares.txt").trim()
            ));
        }
        assert!(!policy_citation_matches(
            &json!({}),
            include_str!("../examples/travel/approval/travel-fares.txt").trim()
        ));
    }
}
