# SDK authentication

Pass an asynchronous getAccessToken callback to the client or provider. Fastgentic asks for a token for each request and shares one pending callback among concurrent requests. The application owns account selection and credential renewal. The SDK sends the resulting bearer token in the Authorization header, omits cookies and rejects redirects. Only explicitly enabled loopback development endpoints accept HTTP.

The local demo binds one fixture identity to its private listener. It cannot qualify customer OIDC, tenant isolation or delegated authority. A private service deployed with one fixed execution identity also requires an identity-aware ingress before it can serve different customer principals. The [qualification record](../evidence/PR-14.md) tracks these gates.


The OIDC qualification profile accepts a bearer ID token per request and validates it through the signed infrastructure provider against a real TLS Vault issuer. delegate(scopes) returns an attenuated, expiring scope receipt. The SDK checks the scopes and expiry. The provider validates the tenant, subject, issuer, audience and session on each request. Tests covered revocation, a foreign signed tenant, an expired token and a broader requested grant. Credentials were generated in a disposable environment. The loopback network and human-work examples continue to use synthetic sessions; selecting a production issuer and mounting its bindings is a distinct deployment step. [OIDC integration](../evidence/pr-14/embedded-oidc.log)
