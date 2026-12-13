//! Authenticated loopback boundary for the real Rig adapter experiment.
//! One private token binds one verified actor and full scope; neither identity
//! nor an endpoint can be supplied in the caller's model request.
use crate::native::{Endpoint, chat_before};
use fastgentic_provider_contracts::model::{
    AdapterChatRequest, Capability, ChatReply, Grant, ModelError, Profile, SecretReference,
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
    stream: TcpStream,
    binding: &Binding,
    resolve: F,
) -> std::io::Result<()>
where
    F: FnOnce(SecretReference) -> Fut,
    Fut: std::future::Future<Output = Result<String, ModelError>>,
{
    serve_one_with_profile_async(stream, binding, || Ok(binding.profile.clone()), resolve).await
}

/// Refresh a trusted named profile only after service identity and scope checks.
/// The callback cannot replace the deployment-owned endpoint or grant.
pub async fn serve_one_with_profile_async<F, Fut>(
    stream: TcpStream,
    binding: &Binding,
    refresh_profile: impl FnOnce() -> Result<Profile, ModelError>,
    resolve: F,
) -> std::io::Result<()>
where
    F: FnOnce(SecretReference) -> Fut,
    Fut: std::future::Future<Output = Result<String, ModelError>>,
{
    serve_one_with_async_profile(
        stream,
        binding,
        || std::future::ready(refresh_profile()),
        resolve,
    )
    .await
}

/// Async profile lookup and credential resolution share one bounded
/// operation. Identity and scope are checked before invoking either callback.
pub async fn serve_one_with_async_profile<P, ProfileFuture, F, Fut>(
    mut stream: TcpStream,
    binding: &Binding,
    refresh_profile: P,
    resolve: F,
) -> std::io::Result<()>
where
    P: FnOnce() -> ProfileFuture,
    ProfileFuture: std::future::Future<Output = Result<Profile, ModelError>>,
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
                let authorized = async {
                    binding
                        .profile
                        .authorize(&binding.grant, actor, scope, Capability::Chat)?;
                    if request.profile != binding.profile.name {
                        return Err(ModelError::InvalidRequest);
                    }
                    let started = tokio::time::Instant::now();
                    let deadline =
                        started + Duration::from_millis(u64::from(binding.profile.timeout_ms));
                    let profile = tokio::time::timeout_at(deadline, refresh_profile())
                        .await
                        .map_err(|_| ModelError::Timeout)??;
                    if profile.name != binding.profile.name
                        || profile.scope != binding.profile.scope
                        || profile.endpoint_binding != binding.profile.endpoint_binding
                    {
                        return Err(ModelError::InvalidProfile);
                    }
                    profile.authorize_chat(&binding.grant, actor, scope, &request)?;
                    let deadline = deadline
                        .min(started + Duration::from_millis(u64::from(profile.timeout_ms)));
                    if tokio::time::Instant::now() >= deadline {
                        return Err(ModelError::Timeout);
                    }
                    Ok((profile, deadline))
                }
                .await;
                match authorized {
                    Err(code) => ChatReply::Rejected { code },
                    Ok((profile, deadline)) => match chat_before(
                        &profile,
                        (&binding.grant, actor, scope),
                        &request,
                        &binding.endpoint,
                        resolve,
                        deadline,
                    )
                    .await
                    {
                        Ok(result) => ChatReply::Completed { result },
                        // Credential/inference dispatch uncertainty is never replayed.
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
