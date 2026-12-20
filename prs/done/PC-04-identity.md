# PC-04 — Rauthy and standard OIDC authentication

**Depends on:** PC-01, PC-02

**Planning status:** Accepted locally on 20 December 2026. [Local evidence](../../docs/evidence/PR-PC-04.md) at `0f4f8c5f8783d02680f1ed8688d22e3c3f31377eaffc6b326e26cf15f78009db`. Hosted release checks remain separate.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

Use a Rust identity solution rather than writing identity management or adding a Java server.

## Inspect and reuse first

Current authentication, Vault-specific OIDC, gateway, authentication models and secret facilities; Rauthy native deployment, standard OIDC discovery/JWKS and claims.

## Implementation scope

- Offer Rauthy as optional standalone Rust IdP profile; use existing enterprise OIDC providers through standard discovery instead of forcing Rauthy. Integrate verified token validation for browser, CLI/device where supported, service clients and SDK sessions; PKCE and secure session handling. Define normalized principal and tenant membership; preserve group/role attributes for policy but do not trust arbitrary client assertions.
- Map issuer/audience and tenant explicitly; validated token expiry, signature, key rotation, session expiry and logout behavior; document service identity and separation of human, agent and service execution. Support local dev explicitly isolated test identity; production must not accept dev tokens. Use framework-supported flows rather than implementing password/token issuance.
- Document provisioning, recovery, key/secret rotation, native deployment/backup and identity migration; use official Rauthy-supported configuration.

## Acceptance criteria (all applicable mandatory)

- [x] Real disposable Rauthy and independent OIDC integration tests: login, refresh/session expiry, logout and role claims; CLI/SDK supported flows verified. Demonstrate key rotation with valid tokens and rejection of invalid issuer/audience/signature/expired tokens.
- [x] Anonymous, cross-tenant, privilege-spoofed and production dev identities cannot gain authenticated access. Agent identity not substituted for human approval.
- [x] Existing local dev setup still works without mandatory IdP service; production profile refuses unsafe dev configuration. Installation/upgrade/rollback evidence with no Java service.

- [x] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [x] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Retire duplicate application login/account solutions and auth parsing; preserve existing Vault-specific identity configuration where legitimate; do not force existing customers to switch IdP.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-04.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
