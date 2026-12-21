# Native gateway sign-in

The default local profile needs no provider. For federation use a dedicated image with
the contents of [oidc.json](../../crates/oidc/rauthy/oidc.json) under `gateway.oidc`.
The packager inventories the file and ingress verifies the digest before discovery.
Set up the matching deployment identity with actor, tenant and minimal scopes.
Remove static bearer hashes, expiries and Vault assertion login bindings from this
deployment. Keep the store service private. A missing mapping denies access.
Map immutable subject IDs from the issuer directory, never names or email addresses.
Each client and subject pair maps to one identity and tenant. Both required lists
are conjunctive. Use different identities for each client. Configure separate clients
restricted to their grant type. Machine kinds are `service` and `agent`.
For an existing provider use `format: rfc9068`, the gateway resource audience
and same-origin discovery, token, authorization, keys and optional device and revocation URLs.
See [supported token profiles](../adr/0054-oidc.md).

## Optional standalone Rauthy

1. Install a verified [Rauthy 0.38.4](https://github.com/sebadob/rauthy/releases/tag/v0.38.4)
   native binary under a dedicated account. In a private persistent working directory
   use `rauthy generate-config` and follow the [setup guide](https://sebadob.github.io/rauthy/getting_started/main.html).
   Generate unique encryption and cluster secrets with the upstream tools. Protect the
   config and key files with owner-only permissions. Never use the test configuration.
2. Set server.pub_url to your public host, server.scheme to https, tls.cert_path
   and tls.key_path to trusted material and webauthn.rp_id and rp_origin to the matching
   domain and HTTPS origin. Limit cluster ports to private peers. Set bootstrap.bootstrap_dir
   to a protected directory containing the edited [client template](../../crates/oidc/rauthy/bootstrap/clients.json).
   Replace both example domains and enroll an administrator with MFA. Run
   `rauthy validate-config` then supervise `rauthy serve` with that working directory.
   Use the admin console for an already initialized database. Provision reviewers and
   assign verified users. Substitute the actual subject and exact discovered issuer.
3. Confirm the client audience, roles and group claims before enabling access. For
   device login register a dedicated public device grant with openid, profile and groups.
   For services register a separate confidential client with only client credentials,
   store its secret externally and use Rust Login::client_secret_post before service
   for Rauthy. Basic is the default for other providers. Ensure the audience matches
   the selected profile. Use separate profiles when clients have different audiences.
4. Rotate signing keys with new IDs and publish both sets through the longest live
   access lifetime plus cache time for planned rotation. For compromised credentials
   disable access first. Rotate client secrets at the issuer and secret store together.
   Test fresh login and old credential denial before reopening.

## Clients

Run `cargo run --locked -p fastgentic-oidc -- ISSUER CLIENT_ID HTTPS_GATEWAY_ORIGIN`
in a trusted terminal. It uses device authorization, checks /capabilities and logs out.
Use only administrator-supplied destinations. Never forward codes or print tokens.

For the browser import `beginLogin` from `@fastgentic/client/oidc`. Supply issuer,
clientId, callback and scopes. Keep the result in the opener, navigate the sign-in
window to its authorization URL, check the callback window and origin, then call
`await pending.finish(callbackURL)` once within five minutes. Strip the callback query
immediately and exclude it from access logs. Pass `session.getAccessToken` directly
to FastgenticClient with a trusted HTTPS endpoint. Concurrent refreshes share a request.
Keep tokens in memory. On failure sign in anew. Await `session.logout()` and report
an unconfirmed provider revocation if false. End the issuer session separately on shared devices.

## Migration and recovery

Snapshot the old configuration, store and grants. Verify a canary in isolation, preserving
actor, tenant, scope and execution IDs. Test a pinned receipt and a fresh invocation.
Drain before switching ingress. Roll back by restoring the prior trusted deployment
against the current store after reconciling revocations. Never replay unknown effects
or re-enable a disabled account. Preserve Vault-backed workload grants where required.

Back up encryption keys separately and test an isolated restore. Follow the
[Rauthy backup guide](https://sebadob.github.io/rauthy/config/backup.html) for Hiqlite
scheduled backups and one-time HQL_BACKUP_RESTORE on a stopped cluster. Clear the
restore setting after restart. Manage PostgreSQL backups independently. Invalidate
all sessions and refresh tokens, reconcile deletions and revocations since the snapshot,
and wait out previously issued access tokens before restoring traffic.
