//! Declarations in embedded core modules; one module can be instantiated many times.
use crate::Error;
use serde_json::{Value, json};
use wasmparser::{Parser, Payload};
pub fn read(bytes: &[u8]) -> Result<Value, Error> {
    let mut memories = vec![];
    let mut tables = vec![];
    for payload in Parser::new(0).parse_all(bytes) {
        match payload.map_err(|_| Error::Incompatible)? {
            Payload::MemorySection(section) => {
                for m in section {
                    let m = m.map_err(|_| Error::Incompatible)?;
                    memories.push(json!({"minimum_pages":m.initial,"maximum_pages":m.maximum,"page_size_log2":m.page_size_log2.unwrap_or(16)}));
                }
            }
            Payload::TableSection(section) => {
                for t in section {
                    let t = t.map_err(|_| Error::Incompatible)?.ty;
                    tables.push(json!({"minimum_elements":t.initial,"maximum_elements":t.maximum}));
                }
            }
            _ => (),
        }
    }
    Ok(json!({"memories":memories,"tables":tables}))
}
