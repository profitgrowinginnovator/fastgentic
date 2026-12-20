//! Discovery and JWT access-token validation for the resident gateway.
//! Trusted operator input selects the issuer. Never follow token-supplied links.
use fastgentic_host::{IdentityVerifier, PrincipalKind, Verification, VerifiedPrincipal};
use jsonwebtoken::{
    Algorithm, DecodingKey, Validation, decode, decode_header,
    jwk::{Jwk, KeyOperations, PublicKeyUse},
};
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{sync::Mutex, time::Instant};
use url::Url;
pub mod client;

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Config {
    issuer: String,
    audience: String,
    format: Format,
    bindings: Vec<Binding>,
}
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Format {
    Rauthy,
    Rfc9068,
}
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Binding {
    client: String,
    subject: String,
    tenant: String,
    identity: String,
    kind: PrincipalKind,
    #[serde(default)]
    required_groups: BTreeSet<String>,
    #[serde(default)]
    required_roles: BTreeSet<String>,
}
#[derive(Deserialize, Clone)]
struct Discovery {
    issuer: String,
    jwks_uri: String,
    authorization_endpoint: String,
    token_endpoint: String,
    revocation_endpoint: Option<String>,
    device_authorization_endpoint: Option<String>,
}
#[derive(Deserialize)]
struct Claims {
    exp: u64,
    iat: u64,
    sub: Option<String>,
    azp: Option<String>,
    client_id: Option<String>,
    typ: Option<String>,
    tenant: Option<String>,
    cnf: Option<serde_json::Value>,
    act: Option<serde_json::Value>,
    #[serde(default)]
    groups: Vec<String>,
    #[serde(default)]
    roles: Vec<String>,
}
#[derive(Clone)]
struct Provider {
    metadata: Discovery,
    http: reqwest::Client,
}
fn valid(s: &str) -> bool {
    !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control)
}
fn endpoint(s: &str, local: bool) -> Option<Url> {
    let url = Url::parse(s).ok()?;
    if !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.query().is_some()
    {
        return None;
    }
    let loopback = match url.host()? {
        url::Host::Domain(name) => {
            let name = name.trim_end_matches('.');
            name == "localhost" || name.ends_with(".localhost")
        }
        url::Host::Ipv4(ip) => ip.is_loopback() || ip.is_unspecified(),
        url::Host::Ipv6(ip) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || ip
                    .to_ipv4_mapped()
                    .is_some_and(|v| v.is_loopback() || v.is_unspecified())
        }
    };
    (if local {
        loopback && matches!(url.scheme(), "https" | "http")
    } else {
        !loopback && url.scheme() == "https"
    })
    .then_some(url)
}
async fn bounded(r: reqwest::Response) -> Option<Vec<u8>> {
    if !r.status().is_success() {
        return None;
    }
    bounded_body(r).await
}
// OAuth grants also need bounded non-success responses to interpret device errors.
async fn bounded_body(mut r: reqwest::Response) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    while let Some(chunk) = r.chunk().await.ok()? {
        if bytes.len() + chunk.len() > 262144 {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    Some(bytes)
}
impl Provider {
    async fn discover(issuer: &str, local: bool) -> Option<Self> {
        Self::with_transport(issuer, local, reqwest::Client::builder()).await
    }
    async fn with_transport(
        issuer: &str,
        local: bool,
        builder: reqwest::ClientBuilder,
    ) -> Option<Self> {
        let base = endpoint(issuer, local)?;
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let http = builder
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .timeout(Duration::from_secs(5))
            .build()
            .ok()?;
        let uri = format!(
            "{}/.well-known/openid-configuration",
            issuer.trim_end_matches('/')
        );
        let metadata: Discovery =
            serde_json::from_slice(&bounded(http.get(uri).send().await.ok()?).await?).ok()?;
        if metadata.issuer != issuer {
            return None;
        }
        for address in [
            &metadata.jwks_uri,
            &metadata.authorization_endpoint,
            &metadata.token_endpoint,
        ]
        .into_iter()
        .chain(metadata.revocation_endpoint.iter())
        .chain(metadata.device_authorization_endpoint.iter())
        {
            if endpoint(address, local)?.origin() != base.origin() {
                return None;
            }
        }
        Some(Self { metadata, http })
    }
}
pub struct Verifier {
    config: Config,
    provider: Provider,
    keys: Mutex<Option<(Instant, Vec<serde_json::Value>)>>,
}
impl Config {
    pub fn validate(&self) -> bool {
        self.check(false)
    }
    fn check(&self, local: bool) -> bool {
        let mut mappings = BTreeSet::new();
        let mut identities = BTreeSet::new();
        endpoint(&self.issuer, local).is_some()
            && valid(&self.audience)
            && (1..=4096).contains(&self.bindings.len())
            && self.bindings.iter().all(|b| {
                [&b.client, &b.subject, &b.identity, &b.tenant]
                    .into_iter()
                    .all(|s| valid(s))
                    && b.required_groups
                        .iter()
                        .chain(&b.required_roles)
                        .all(|s| valid(s))
                    && (b.kind != PrincipalKind::Human || b.subject != b.client)
                    && mappings.insert((&b.client, &b.subject))
                    && identities.insert(&b.identity)
            })
    }
}
impl Verifier {
    pub async fn discover(config: Config) -> Option<Self> {
        Self::connect(config, false).await
    }
    async fn connect(config: Config, local: bool) -> Option<Self> {
        if !config.check(local) {
            return None;
        }
        let provider = Provider::discover(&config.issuer, local).await?;
        Some(Self {
            config,
            provider,
            keys: Mutex::new(None),
        })
    }
    async fn key(&self, kid: &str) -> Option<Jwk> {
        let mut cache = self.keys.lock().await;
        let find = |keys: &[serde_json::Value]| {
            let mut matches = keys.iter().filter(|k| k["kid"].as_str() == Some(kid));
            let key = matches.next()?;
            if matches.next().is_some() {
                return None;
            }
            serde_json::from_value::<Jwk>(key.clone()).ok()
        };
        if let Some((at, keys)) = &*cache {
            let found = find(keys);
            if at.elapsed() < Duration::from_secs(30)
                && (found.is_some() || at.elapsed() < Duration::from_secs(1))
            {
                return found;
            }
        }
        #[derive(Deserialize)]
        struct Keys {
            keys: Vec<serde_json::Value>,
        }
        let bytes = bounded(
            self.provider
                .http
                .get(&self.provider.metadata.jwks_uri)
                .send()
                .await
                .ok()?,
        )
        .await?;
        let Keys { keys } = serde_json::from_slice(&bytes).ok()?;
        if keys.len() > 128 {
            return None;
        }
        let result = find(&keys);
        *cache = Some((Instant::now(), keys));
        result
    }
    pub async fn principal(&self, token: &str) -> Option<VerifiedPrincipal> {
        if !(16..=8192).contains(&token.len()) {
            return None;
        }
        let header = decode_header(token).ok()?;
        if header.crit.is_some()
            || !matches!(
                header.alg,
                Algorithm::RS256 | Algorithm::ES256 | Algorithm::EdDSA
            )
        {
            return None;
        }
        let kid = header.kid.filter(|s| valid(s))?;
        let jwk = self.key(&kid).await?;
        if jwk
            .common
            .public_key_use
            .as_ref()
            .is_some_and(|u| u != &PublicKeyUse::Signature)
            || jwk
                .common
                .key_operations
                .as_ref()
                .is_some_and(|ops| !ops.contains(&KeyOperations::Verify))
            || jwk
                .common
                .key_algorithm
                .is_some_and(|alg| alg.to_string() != format!("{:?}", header.alg))
        {
            return None;
        }
        let key = DecodingKey::from_jwk(&jwk).ok()?;
        let mut v = Validation::new(header.alg);
        v.leeway = 0;
        v.validate_nbf = true;
        v.set_required_spec_claims(&["exp", "iat", "iss", "aud"]);
        v.set_issuer(&[&self.config.issuer]);
        v.set_audience(&[&self.config.audience]);
        let c = decode::<Claims>(token, &key, &v).ok()?.claims;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
        if c.iat > now.as_secs()
            || c.exp <= now.as_secs()
            || c.exp - c.iat > 86400
            || c.act.is_some()
            || c.cnf.is_some()
        {
            return None;
        }
        let client = match self.config.format {
            Format::Rauthy if c.typ.as_deref() == Some("Bearer") => c.azp?,
            Format::Rfc9068
                if header
                    .typ
                    .as_deref()
                    .is_some_and(|t| t.eq_ignore_ascii_case("at+jwt")) =>
            {
                c.client_id?
            }
            _ => return None,
        };
        let b = self.config.bindings.iter().find(|b| {
            b.client == client
                && match &c.sub {
                    Some(sub) => sub == &b.subject,
                    None => {
                        matches!(self.config.format, Format::Rauthy)
                            && b.kind == PrincipalKind::Service
                            && b.subject == client
                    }
                }
        })?;
        if c.tenant.as_ref().is_some_and(|t| t != &b.tenant)
            || c.groups.len() + c.roles.len() > 128
            || !c.groups.iter().chain(&c.roles).all(|s| valid(s))
            || !b.required_groups.iter().all(|g| c.groups.contains(g))
            || !b.required_roles.iter().all(|r| c.roles.contains(r))
        {
            return None;
        }
        Some(VerifiedPrincipal {
            issuer: self.config.issuer.clone(),
            subject: b.subject.clone(),
            client,
            tenant: b.tenant.clone(),
            identity: b.identity.clone(),
            kind: b.kind,
            roles: c.roles,
            groups: c.groups,
            expiry: Instant::now().checked_add(Duration::from_secs(c.exp).checked_sub(now)?)?,
        })
    }
}
impl IdentityVerifier for Verifier {
    fn verify<'a>(&'a self, token: &'a str) -> Verification<'a> {
        Box::pin(self.principal(token))
    }
}

#[cfg(test)]
mod live;
