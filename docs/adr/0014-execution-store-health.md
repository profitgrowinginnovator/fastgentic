# ADR-0014 — Version the execution-store health response

Accepted by the owner for PR-10. The original native decoder rejected a working store because its health response omitted the field named after SQLite. The original reproducer output records the failure. [Historical failure](../evidence/pr-10/health-contract.log)

The current health envelope is illustrated below.

```json
{"type":"health","value":{"contract_version":1,"provider":"future.engine","version":"build-z","schema":1,"health":"healthy","ready":true}}
```

The consumer checks the health payload version and the persistent execution-record schema independently. The provider identifier and implementation version are opaque strings. The health indicator admits healthy, degraded and unhealthy. Readiness determines whether durable operations may start. A degraded store may still accept operations. An unhealthy store claiming readiness is malformed. A well-formed compatible store reporting unready yields unavailable. Incompatible versions, unknown fields and malformed responses fail closed.

Exactly two historical shapes receive defaults. A response containing only sqlite and schema maps to provider sqlite and the released engine version. A response containing only provider, version and schema keeps those values. Both imply contract 1 and healthy/ready. Existing SQLite components can continue emitting their released representation. A provider name confers no authority.

The host change applies to every execution-store route. A new store implementing the same WIT and health protocol can register through a signed infrastructure component. The consumer also checks the operation, tenant, execution identifier and persistent record schema on applicable replies before allowing native lifecycle transitions. [Contract](../../crates/contracts/src/health.rs) · [Tests](../../crates/contracts/tests/health.rs) · [Signed component calls](../evidence/pr-10/signed-health.log)

Qualification and binary freeze are separate release steps. Deploy the compatible reader before a new-format provider. Rolling back the reader requires selecting an old-reader-compatible provider and retaining its durable state. There is no automatic data migration or provider substitution.
