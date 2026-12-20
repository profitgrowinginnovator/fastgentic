//! Conversation reads and turns over the existing durable execution records.
use crate::execution_state::valid_execution_id;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConversationQuery {
    pub conversation: String,
    pub after: Option<String>,
}

impl ConversationQuery {
    pub fn valid(&self) -> bool {
        valid_execution_id(&self.conversation)
            && self.after.as_deref().is_none_or(valid_execution_id)
    }
}

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConversationTurnInput {
    pub conversation: String,
    pub alias: String,
    pub key: String,
    pub input: Value,
}

impl ConversationTurnInput {
    pub fn valid(&self) -> bool {
        valid_execution_id(&self.conversation)
            && (1..=128).contains(&self.alias.len())
            && (1..=128).contains(&self.key.len())
            && self
                .key
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
            && self.input.to_string().len() <= 12_000
    }
}

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConversationMessageQuery {
    pub conversation: String,
    pub reference: String,
}

impl ConversationMessageQuery {
    pub fn message(&self) -> Option<(&str, bool)> {
        let (execution, kind) = self.reference.split_once(':')?;
        if !valid_execution_id(&self.conversation) || !valid_execution_id(execution) {
            return None;
        }
        match kind {
            "input" => Some((execution, false)),
            "output" => Some((execution, true)),
            _ => None,
        }
    }
}
