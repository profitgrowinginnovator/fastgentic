//! An authenticated read of a durable execution at a client revision.
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExecutionStateQuery {
    pub execution: String,
    pub after: Option<u64>,
}

impl ExecutionStateQuery {
    pub fn valid(&self) -> bool {
        valid_execution_id(&self.execution)
            && self
                .after
                .is_none_or(|revision| revision <= 9_007_199_254_740_991)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExecutionTransitionsQuery {
    pub execution: String,
    pub after: Option<String>,
    #[serde(default)]
    pub include_presentation: bool,
}

impl ExecutionTransitionsQuery {
    pub fn valid(&self) -> bool {
        valid_execution_id(&self.execution)
            && self.after.as_ref().is_none_or(|cursor| {
                !cursor.is_empty() && cursor.len() <= 256 && !cursor.chars().any(char::is_control)
            })
    }
}

pub(crate) fn valid_execution_id(value: &str) -> bool {
    (1..=160).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
}
