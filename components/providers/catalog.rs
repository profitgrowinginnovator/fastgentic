use crate::fastgentic::runtime::types::ErrorCode;
use fastgentic_records::catalog::Error;
pub fn map(error: Error) -> ErrorCode {
    match error {
        Error::Conflict => ErrorCode::Conflict,
        Error::Denied => ErrorCode::Denied,
        Error::Invalid => ErrorCode::InvalidInput,
        Error::Incompatible => ErrorCode::Incompatible,
        Error::Limit => ErrorCode::Exhausted,
        Error::Unavailable => ErrorCode::Unavailable,
    }
}
