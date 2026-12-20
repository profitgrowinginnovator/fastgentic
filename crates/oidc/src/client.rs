//! Public client login for browser redirects or a registered CLI callback.
//! No cookies, persistent tokens or application-provided credentials.
use super::*;
use oauth2::{
    basic::{BasicClient, BasicTokenResponse, BasicTokenType},
    *,
};
use std::io;

type OAuth =
    BasicClient<EndpointSet, EndpointMaybeSet, EndpointNotSet, EndpointMaybeSet, EndpointSet>;
pub struct Login {
    client: OAuth,
    transport: Transport,
}
struct Transport(reqwest::Client);
pub struct Pending {
    client: Login,
    state: CsrfToken,
    verifier: PkceCodeVerifier,
    deadline: Instant,
}
pub struct Session {
    client: Login,
    response: BasicTokenResponse,
    expiry: Instant,
}

impl<'a> AsyncHttpClient<'a> for Transport {
    type Error = io::Error;
    type Future = std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<HttpResponse, io::Error>> + Send + 'a>,
    >;
    fn call(&'a self, request: HttpRequest) -> Self::Future {
        Box::pin(async move {
            let failed = || io::Error::other("issuer request failed");
            let request = request.try_into().map_err(|_| failed())?;
            let reply = self.0.execute(request).await.map_err(|_| failed())?;
            let mut response = http::Response::builder().status(reply.status());
            if let Some(content) = reply.headers().get(http::header::CONTENT_TYPE) {
                response = response.header(http::header::CONTENT_TYPE, content)
            }
            response
                .body(bounded_body(reply).await.ok_or_else(failed)?)
                .map_err(|_| failed())
        })
    }
}
impl Login {
    pub async fn discover(issuer: &str, client: &str) -> Option<Self> {
        Self::new(Provider::discover(issuer, false).await?, client)
    }
    pub(super) fn new(provider: Provider, id: &str) -> Option<Self> {
        if !valid(id) {
            return None;
        }
        let d = provider.metadata;
        let client = BasicClient::new(ClientId::new(id.into()))
            .set_auth_uri(AuthUrl::new(d.authorization_endpoint).ok()?)
            .set_token_uri(TokenUrl::new(d.token_endpoint).ok()?)
            .set_device_authorization_url_option(
                d.device_authorization_endpoint
                    .map(DeviceAuthorizationUrl::new)
                    .transpose()
                    .ok()?,
            )
            .set_revocation_url_option(
                d.revocation_endpoint
                    .map(RevocationUrl::new)
                    .transpose()
                    .ok()?,
            );
        Some(Self {
            client,
            transport: Transport(provider.http),
        })
    }
    pub fn begin(mut self, callback: &str, scopes: &[String]) -> Option<(Url, Pending)> {
        let callback_url = Url::parse(callback).ok()?;
        if endpoint(callback, false).is_none()
            && !(callback_url.host_str() == Some("127.0.0.1") && endpoint(callback, true).is_some())
        {
            return None;
        }
        self.client = self
            .client
            .set_redirect_uri(RedirectUrl::new(callback.to_owned()).ok()?);
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let (url, state) = self
            .client
            .authorize_url(CsrfToken::new_random)
            .set_pkce_challenge(challenge)
            .add_scopes(scopes.iter().cloned().map(Scope::new))
            .url();
        Some((
            url,
            Pending {
                client: self,
                state,
                verifier,
                deadline: Instant::now() + Duration::from_secs(300),
            },
        ))
    }
    pub async fn device(
        self,
        scopes: &[String],
        display: impl FnOnce(&str, &str),
    ) -> Option<Session> {
        self.try_device(scopes, |uri, code| {
            display(uri, code);
            Some(())
        })
        .await
    }
    /// Stop before polling if the interactive channel cannot display the challenge.
    pub async fn try_device(
        self,
        scopes: &[String],
        display: impl FnOnce(&str, &str) -> Option<()>,
    ) -> Option<Session> {
        let details: StandardDeviceAuthorizationResponse = self
            .client
            .exchange_device_code()
            .ok()?
            .add_scopes(scopes.iter().cloned().map(Scope::new))
            .request_async(&self.transport)
            .await
            .ok()?;
        let uri = details.verification_uri().as_str();
        if endpoint(uri, self.client.auth_uri().url().scheme() == "http")?.origin()
            != self.client.auth_uri().url().origin()
            || !valid(details.user_code().secret())
        {
            return None;
        }
        display(uri, details.user_code().secret())?;
        let response = self
            .client
            .exchange_device_access_token(&details)
            .request_async(
                &self.transport,
                tokio::time::sleep,
                Some(Duration::from_secs(600)),
            )
            .await
            .ok()?;
        self.session(response)
    }
    /// Select client_secret_post for issuers that require credentials in the form.
    pub fn client_secret_post(mut self) -> Self {
        self.client = self.client.set_auth_type(AuthType::RequestBody);
        self
    }
    pub async fn service(mut self, secret: ClientSecret, scopes: &[String]) -> Option<Session> {
        self.client = self.client.set_client_secret(secret);
        let response = self
            .client
            .exchange_client_credentials()
            .add_scopes(scopes.iter().cloned().map(Scope::new))
            .request_async(&self.transport)
            .await
            .ok()?;
        self.session(response)
    }
    fn session(self, response: BasicTokenResponse) -> Option<Session> {
        if response.token_type() != &BasicTokenType::Bearer
            || !(16..=8192).contains(&response.access_token().secret().len())
        {
            return None;
        }
        let life = response.expires_in()?;
        if life.is_zero() || life > Duration::from_secs(86400) {
            return None;
        }
        Some(Session {
            client: self,
            response,
            expiry: Instant::now().checked_add(life)?,
        })
    }
}
impl Pending {
    /// Consuming the pending authorization prevents callback reuse.
    pub async fn finish(self, code: String, state: &str) -> Option<Session> {
        if self.state.secret() != state
            || Instant::now() >= self.deadline
            || code.is_empty()
            || code.len() > 4096
        {
            return None;
        }
        let response = self
            .client
            .client
            .exchange_code(AuthorizationCode::new(code))
            .set_pkce_verifier(self.verifier)
            .request_async(&self.client.transport)
            .await
            .ok()?;
        self.client.session(response)
    }
}
impl Session {
    pub fn access(&self) -> Option<&str> {
        (Instant::now() < self.expiry).then(|| self.response.access_token().secret().as_str())
    }
    pub async fn refresh(self) -> Option<Self> {
        let old = self.response.refresh_token()?;
        let mut response = self
            .client
            .client
            .exchange_refresh_token(old)
            .request_async(&self.client.transport)
            .await
            .ok()?;
        if response.refresh_token().is_none() {
            response.set_refresh_token(Some(old.clone()))
        }
        self.client.session(response)
    }
    /// Always consume the local session. Report whether provider revocation succeeded.
    pub async fn logout(self) -> bool {
        let mut revoked = true;
        for token in self
            .response
            .refresh_token()
            .cloned()
            .map(StandardRevocableToken::from)
            .into_iter()
            .chain([self.response.access_token().clone().into()])
        {
            let Ok(request) = self.client.client.revoke_token(token) else {
                return false;
            };
            revoked &= request.request_async(&self.client.transport).await.is_ok()
        }
        revoked
    }
}
