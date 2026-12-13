# PR-20-add-5 acceptance

Completed for the documented source-adapter/operator deployment scope on
2026-12-13. This record covers the brief's model-provider and end-to-end workflow
requirements; it does not assert paid-vendor, deployed-cloud, Windows private-file
or additional website-platform qualification.

| Requirement | Executable implementation and result |
| --- | --- |
| Owned neutral contracts; genuine pinned Rig | Rig 0.44.0 remains in an isolated native workspace under ADR 0027. Actual signed P3 carriers use the existing generic ABI. No Greentic code, Rig WIT types, kernel/compiler changes or original guest-source changes. |
| Scoped named profiles; Ollama and an external dialect | Real CLI-managed local configuration plus schema-3 signed PostgreSQL/OIDC/Vault profile resolution. Genuine Rig Ollama/OpenAI-compatible protocol tests; separately recorded live Ollama chat/profile test. Fixed endpoint registry, per-binding secret authority, SSRF/redirect/body/deadline checks. |
| Chat, streaming, structured output and continuation | Separate typed operations and grants. Real signed chat/structured/anonymous and credentialed streaming/embedding database paths. Stream cancellation, safe partial output, usage, bounded backpressure and no reconnect. Actual Rig native continuation survives process restart privately; one-use scoped references reject wrong identity/format/definitions/expiry. |
| Tool execution remains Fastgentic-owned | Validated model proposals; independently signed runtime; scoped preapproval checkpoint precedes real journaled writes. Actual missing/revoked approval, policy tombstone, quota, structured final result, kernel/native restart, duplicate drive and post-write model outage checks pass. |
| Versioned knowledge embeddings | Separate signed policy-index store/runtime, genuine Rig embedding route, ACL/version/CAS checks, dimension/model/preprocessing binding, explicit authorized reindex and deletion. No silent mixed-vector migration. |
| Fresh scoped credentials | Per-call primary profile/revision checks, real signed identity, fresh workload/Vault authority and scoped key unwrap. Rotation reaches actual HTTP headers; revocation denies before SQL/assertion access. Journal/table/WAL/diagnostic plaintext scans pass. |
| End-to-end demonstration and compatibility | Local CLI-managed signed tool/structured workflow plus actual signed PostgreSQL/OIDC/Vault library and schema-3 process. Existing published Ollama/House Buying/Travel providers and their 110 original guest source files remain unchanged. Existing prepared workflows stay available; the new source adapter is an explicit parallel installation, not an untested replacement of pinned demo contracts. |

Current setup and provider matrix are in
[configuration and secrets](../../configuration-and-secrets.md),
[native deployment](../../demos/signed-model-backend.md),
[tools and custody](../../demos/model-tools.md),
[streaming](../../demos/model-streaming.md),
[structured output](../../demos/structured-model-output.md) and
[embedding/RAG profiles](../../demos/rig-embeddings.md). README links these paths.
The public CLI's config/secret operations are integrated; the separate Rig
executable is built and installed from source by the operator. No new public
REST/SDK business contract is invented. Existing token files/data are preserved.

Actual signed qualification is recorded in
[chat/database](model-boundary/signed-database-rig.md),
[structured/database](model-boundary/structured-database.md),
[streaming](model-boundary/streaming-signed.md),
[credentialed streaming](model-boundary/streaming-credentialed.md),
[embeddings/RAG](model-boundary/embeddings-rag.md) and
[tools/continuations](model-boundary/tools-continuations.md).
Final tool source: local signed workflow **1 passed, 183.94s**;
signed PostgreSQL/OIDC/Vault tools **1 passed, 203.72s**;
native protocol/process regression **36 passed**; neutral contracts **25 passed**.
Formatting, Clippy, component validation, Actionlint and dependency audits pass
with the recorded pre-existing audit limitation/warning. Registry tuples retain
all 453 root and 364 SDK checksums. Inventory contains 132 pinned guest entries.

CI runs genuine deterministic Rig protocol tests, including tool/storage tests
on qualified Unix paths. Actual signed-service tests are explicit prerequisite-
dependent integrations, never replaced with mock dispatch. Hosted six-platform
compilation does not qualify Windows private storage or full prepared websites.
Live providers are opt-in; no paid credentials are mandatory for core tests.

Deployment/recovery limits remain explicit: native private continuation storage
is not encrypted-at-rest or HA; scoped preapproval is not human attestation;
unknown effects require reconciliation; no universal exactly-once or provider
schema enforcement is claimed. Drain pinned old-format histories for upgrade or
rollback. Public release 0.3.1 still requires its own normal protected merge,
same-source runtime/packaging gates, immutable GitHub assets and crates.io result.
