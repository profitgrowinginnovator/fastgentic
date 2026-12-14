//! Managed .env records are data, never shell input. Shared by native storage
//! and the actual P3 configuration reader; no filesystem or SDK dependency.
use serde::{Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
const LIMIT: usize = 1024 * 1024;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidData,
    Exhausted,
}
pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<BTreeMap<String, T>, Error> {
    if bytes.len() > LIMIT {
        return Err(Error::Exhausted);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Error::InvalidData)?;
    let mut records = BTreeMap::new();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, quoted) = line.split_once('=').ok_or(Error::InvalidData)?;
        let key = key.strip_prefix("FG_").ok_or(Error::InvalidData)?;
        let key = String::from_utf8(hex::decode(key).map_err(|_| Error::InvalidData)?)
            .map_err(|_| Error::InvalidData)?;
        crate::identifier(&key).map_err(|_| Error::InvalidData)?;
        let json: String = serde_json::from_str(quoted).map_err(|_| Error::InvalidData)?;
        let record = serde_json::from_str(&json).map_err(|_| Error::InvalidData)?;
        if records.len() >= 256 {
            return Err(Error::Exhausted);
        }
        if records.insert(key, record).is_some() {
            return Err(Error::InvalidData);
        }
    }
    Ok(records)
}
pub fn encode<T: Serialize>(records: &BTreeMap<String, T>) -> Result<Vec<u8>, Error> {
    use std::io::Write;
    struct Bound(Vec<u8>);
    impl Write for Bound {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if self.0.len().saturating_add(bytes.len()) > LIMIT {
                return Err(std::io::Error::other("record byte budget exceeded"));
            }
            self.0.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    if records.len() > 256 {
        return Err(Error::Exhausted);
    }
    let mut output = Bound(
        b"# Fastgentic private development values; never source or commit this file.\n".to_vec(),
    );
    for (key, record) in records {
        crate::identifier(key).map_err(|_| Error::InvalidData)?;
        let mut json = Bound(Vec::new());
        serde_json::to_writer(&mut json, record).map_err(|_| Error::Exhausted)?;
        let json = String::from_utf8(json.0).map_err(|_| Error::InvalidData)?;
        write!(output, "FG_{}=", hex::encode(key)).map_err(|_| Error::Exhausted)?;
        serde_json::to_writer(&mut output, &json).map_err(|_| Error::Exhausted)?;
        output.write_all(b"\n").map_err(|_| Error::Exhausted)?;
    }
    Ok(output.0)
}
