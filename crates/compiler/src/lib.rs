mod build;
mod declarations;
pub mod json;
mod sandbox;
pub use build::*;
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid definition: {0}")]
    Invalid(&'static str),
    #[error("unknown kind or missing dependency")]
    UnknownKind,
    #[error("schema validation failed")]
    Schema,
    #[error("locked digest mismatch")]
    Digest,
    #[error("incompatible component ABI")]
    Incompatible,
    #[error("sandbox lowering failed")]
    Lowering,
    #[error("composition failed")]
    Composition,
    #[error("JSON parsing failed: {0}")]
    Json(#[from] serde_json::Error),
    #[error("filesystem operation failed: {0}")]
    Io(#[from] std::io::Error),
}
