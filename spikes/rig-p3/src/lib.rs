//! Boundary experiment, not a packaged or qualified production model service.
#[cfg(all(feature = "http-tls", not(target_arch = "wasm32")))]
pub mod continuations;
#[cfg(all(feature = "http-tls", not(target_arch = "wasm32")))]
pub mod database;
#[cfg(all(
    feature = "http-tls",
    feature = "decision-models",
    not(target_arch = "wasm32")
))]
mod decisions;
#[cfg(all(feature = "http-tls", not(target_arch = "wasm32")))]
pub mod embeddings;
#[cfg(all(feature = "http-tls", not(target_arch = "wasm32")))]
pub mod native;
#[cfg(all(feature = "http-tls", not(target_arch = "wasm32")))]
pub mod native_service;
#[cfg(all(feature = "http-tls", not(target_arch = "wasm32")))]
mod native_transport;
#[cfg(all(feature = "http-tls", not(target_arch = "wasm32")))]
pub mod stream;
#[cfg(all(feature = "http-tls", not(target_arch = "wasm32")))]
mod stream_secrets;
#[cfg(all(feature = "http-tls", not(target_arch = "wasm32")))]
pub mod structured;
#[cfg(all(feature = "http-tls", not(target_arch = "wasm32")))]
pub mod tools;
