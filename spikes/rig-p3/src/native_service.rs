//! Authenticated loopback boundary for the real Rig adapter experiment.
//! One private token binds one verified actor and full scope; neither identity
//! nor an endpoint can be supplied in the caller's model request.
use crate::native::{Endpoint, chat_async};
use fastgentic_provider_contracts::model::{
    AdapterChatRequest, ChatReply, Grant, ModelError, Profile, SecretReference,
};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

const REQUEST_LIMIT: usize = 70 * 1024;
const REPLY_LIMIT: usize = 1024 * 1024;

/// Constructed by native deployment code, never deserialized from worker input.
/// The service token is distinct from the model credential and signing keys.
pub struct Binding {
    pub profile: Profile,
    pub grant: Grant,
    pub endpoint: Endpoint,
    pub token: [u8; 64],
}

fn authenticates(expected: &[u8; 64], actual: &[u8; 64]) -> bool {
    expected
        .iter()
        .zip(actual)
        .fold(0u8, |difference, (a, b)| difference | (a ^ b))
        == 0
}

async fn request(stream: &mut TcpStream) -> std::io::Result<([u8; 64], Vec<u8>)> {
    let mut token = [0; 64];
    stream.read_exact(&mut token).await?;
    let size = stream.read_u32().await? as usize;
    if size > REQUEST_LIMIT {
        return Err(std::io::Error::other(
            "model request exceeds its byte budget",
        ));
    }
    let mut bytes = vec![0; size];
    stream.read_exact(&mut bytes).await?;
    Ok((token, bytes))
}

/// Exactly one bounded operation per connection; no retry or redirect carrier.
/// The owner bounds concurrent connections and cancels by dropping this future.
pub async fn serve_one(
    stream: TcpStream,
    binding: &Binding,
    resolve: impl FnOnce(&SecretReference) -> Result<String, ModelError>,
) -> std::io::Result<()> {
    serve_one_async(stream, binding, |reference| {
        std::future::ready(resolve(&reference))
    })
    .await
}

/// Async credential delivery retains the same authenticated, one-effect carrier.
pub async fn serve_one_async<F, Fut>(
    mut stream: TcpStream,
    binding: &Binding,
    resolve: F,
) -> std::io::Result<()>
where
    F: FnOnce(SecretReference) -> Fut,
    Fut: std::future::Future<Output = Result<String, ModelError>>,
{
    if !stream.local_addr()?.ip().is_loopback() || !stream.peer_addr()?.ip().is_loopback() {
        return Err(std::io::Error::other(
            "model service requires loopback transport",
        ));
    }
    let (token, bytes) = tokio::time::timeout(Duration::from_secs(2), request(&mut stream))
        .await
        .map_err(|_| std::io::Error::other("model request deadline exceeded"))??;
    let reply = if !authenticates(&binding.token, &token) {
        ChatReply::Rejected {
            code: ModelError::Denied,
        }
    } else {
        match rig_core::serde_json::from_slice::<AdapterChatRequest>(&bytes) {
            Err(_) => ChatReply::Rejected {
                code: ModelError::InvalidRequest,
            },
            Ok(call) if call.schema_version != 1 => ChatReply::Rejected {
                code: ModelError::InvalidRequest,
            },
            Ok(call) => {
                let actor = &call.actor;
                let scope = &call.scope;
                let request = call.request;
                match binding
                    .profile
                    .authorize_chat(&binding.grant, actor, scope, &request)
                {
                    Err(code) => ChatReply::Rejected { code },
                    Ok(()) => match chat_async(
                        &binding.profile,
                        &binding.grant,
                        actor,
                        scope,
                        &request,
                        &binding.endpoint,
                        resolve,
                    )
                    .await
                    {
                        Ok(result) => ChatReply::Completed { result },
                        // Conservatively preserve uncertainty after adapter dispatch.
                        // A failed HTTP/model call is never a known no-effect rejection.
                        Err(code) => ChatReply::UnknownEffect { code },
                    },
                }
            }
        }
    };
    let bytes = rig_core::serde_json::to_vec(&reply)
        .map_err(|_| std::io::Error::other("model reply encoding failed"))?;
    if bytes.len() > REPLY_LIMIT {
        return Err(std::io::Error::other("model reply exceeds its byte budget"));
    }
    tokio::time::timeout(Duration::from_secs(2), async {
        stream.write_u32(bytes.len() as u32).await?;
        stream.write_all(&bytes).await?;
        stream.shutdown().await
    })
    .await
    .map_err(|_| std::io::Error::other("model reply deadline exceeded"))?
}
