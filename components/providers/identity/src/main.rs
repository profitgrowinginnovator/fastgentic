wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    net::SocketAddr,
    time::{SystemTime, UNIX_EPOCH},
};
#[path = "../../https-json.rs"]
mod https;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    endpoint: SocketAddr,
    server_name: String,
    issuer: String,
    audience: String,
    subject: String,
    actor: String,
    tenant: String,
    max_grants: BTreeSet<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    op: String,
    scopes: BTreeSet<String>,
    assertion: Option<String>,
}
#[derive(Deserialize)]
struct Claims {
    iss: String,
    aud: String,
    sub: String,
    exp: u64,
    iat: u64,
    tenant: String,
    actor: String,
    grants: BTreeSet<String>,
}
fn authorize(ctx: &Context, input: &[u8]) -> Result<Value, ErrorCode> {
    if ctx.capability != "identity" || !ctx.scopes.iter().any(|s| s == "identity:validate") {
        return Err(ErrorCode::Denied);
    }
    let request: Request = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    if !matches!(request.op.as_str(), "authorize" | "delegate" | "exchange")
        || (request.op == "exchange") != request.assertion.is_some()
        || request.scopes.len() > 128
        || request.scopes.iter().any(|s| s.is_empty() || s.len() > 256)
    {
        return Err(ErrorCode::InvalidInput);
    }
    if request.op == "delegate" && !ctx.scopes.iter().any(|s| s == "identity:delegate") {
        return Err(ErrorCode::Denied);
    }
    let config: Binding = serde_json::from_slice(&https::file("/binding/config.json", 16384)?)
        .map_err(|_| ErrorCode::Incompatible)?;
    if config.tenant != ctx.tenant || config.actor != ctx.actor {
        return Err(ErrorCode::Denied);
    }
    let stored_token;
    let token = if let Some(assertion) = request.assertion.as_deref() {
        if !(16..=8192).contains(&assertion.len()) {
            return Err(ErrorCode::InvalidInput);
        }
        assertion
    } else {
        stored_token = https::file("/binding/id-token", 8192)?;
        std::str::from_utf8(&stored_token).map_err(|_| ErrorCode::Denied)?
    };
    let session = https::file("/binding/session", 2048)?;
    let session = std::str::from_utf8(&session).map_err(|_| ErrorCode::Denied)?;
    // Introspection verifies the ID token. lookup-self separately checks that
    // the issuing subject's session is still active after revocation.
    let call = |path, payload| {
        https::request(
            config.endpoint,
            &config.server_name,
            "X-Vault-Token",
            session,
            path,
            payload,
        )
    };
    let current = call("/v1/auth/token/lookup-self", None)?;
    if current["data"]["entity_id"] != config.subject
        || current["data"]["ttl"].as_u64().unwrap_or(0) == 0
    {
        return Err(ErrorCode::Denied);
    }
    let verdict = call(
        "/v1/identity/oidc/introspect",
        Some(json!({"token":token,"client_id":config.audience})),
    )?;
    if verdict["active"] != true {
        return Err(ErrorCode::Denied);
    }
    let mut parts = token.split('.');
    let (_, Some(payload), Some(_), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(ErrorCode::Denied);
    };
    let decoded = URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(|_| ErrorCode::Denied)?;
    let c: Claims = serde_json::from_slice(&decoded).map_err(|_| ErrorCode::Denied)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ErrorCode::Unavailable)?
        .as_secs();
    if c.iss != config.issuer
        || c.aud != config.audience
        || c.sub != config.subject
        || c.tenant != ctx.tenant
        || c.actor != ctx.actor
        || c.iat > now
        || c.exp <= now
    {
        return Err(ErrorCode::Denied);
    }
    let grants: BTreeSet<_> = request
        .scopes
        .intersection(&config.max_grants)
        .filter(|g| c.grants.contains(*g))
        .cloned()
        .collect();
    if request.op == "delegate"
        && (grants != request.scopes || grants.iter().any(|g| !ctx.scopes.contains(g)))
    {
        return Err(ErrorCode::Denied);
    }
    let expires = c
        .exp
        .min(now.saturating_add(current["data"]["ttl"].as_u64().unwrap_or(0)));
    Ok(
        json!({"contract_version":1,"tenant":c.tenant,"actor":c.actor,"scopes":grants,"expires_unix_ms":expires.checked_mul(1000).ok_or(ErrorCode::Denied)?}),
    )
}
struct Identity;
impl exports::fastgentic::runtime::application::Guest for Identity {
    fn describe() -> Vec<u8> {
        br#"{"provider":"vault-oidc","capability":"identity"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        Self::describe()
    }
    async fn step(ctx: Context, input: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        match authorize(&ctx, &input) {
            Ok(v) => StepResult::Completed(v.to_string().into_bytes()),
            Err(code) => StepResult::Failed(Failure {
                code,
                retryable: false,
            }),
        }
    }
}
export!(Identity);
fn main() {}
