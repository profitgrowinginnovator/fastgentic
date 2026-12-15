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
        (1..=160).contains(&self.execution.len())
            && self
                .execution
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
            && self
                .after
                .is_none_or(|revision| revision <= 9_007_199_254_740_991)
    }
}
