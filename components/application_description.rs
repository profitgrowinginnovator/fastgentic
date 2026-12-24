//! Shared by application guests. Keep the v1 description byte-for-byte for
//! definitions without deployment metadata. The compiler binds the canonical
//! definition into the component, so discovery never needs a host callback.
pub fn describe(legacy: &[u8], definition: &[u8]) -> Vec<u8> {
    use serde_json::Value;
    let Ok(mut app) = serde_json::from_slice::<Value>(definition) else {
        return legacy.to_vec();
    };
    let Some(deployment) = app.as_object_mut().and_then(|o| o.remove("deployment")) else {
        return legacy.to_vec();
    };
    let mut response: Value = serde_json::from_slice(legacy).expect("static guest description");
    response["deployment"] = deployment;
    serde_json::to_vec(&response).expect("JSON deployment")
}
