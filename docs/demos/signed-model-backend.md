# Signed database model adapter

This is the source-checkout operator path for the model/configuration/secrets
bundle. Public CLI packaging and the prepared demo migration remain in progress.
The locally qualified process uses real signed PostgreSQL, OIDC and Vault key
providers. It serves chat, validated structured output and anonymous text
streaming and dedicated embeddings. Credentialed streaming, tools and continuations remain
unavailable.

Build the native adapter from its owning checkout:

```sh
cargo build --locked --manifest-path spikes/rig-p3/Cargo.toml \
  --features signed-database --bin rig-adapter
```

Run that checkout's resulting `rig-adapter` executable with exactly one private
deployment JSON path. A successful startup emits one JSON readiness record with
`backend: "signed-database"`, its bound loopback address and owned process ID.
Readiness verifies local loading; it does not probe a model or consume credentials.

Use deployment schema 3 with `local_development: false`. For structured output,
install named `structured_schemas` and permit the `structured` capability as
described in [the structured output guide](structured-model-output.md).
The profile and deployment grants may permit chat, structured output or both;
structured operation does not require chat permission.
For embeddings, permit `embeddings` and install the profile's explicit revision,
dimensions and preprocessing settings. Embedding permission does not grant chat
or structured output. See [embedding profiles and RAG indexes](rig-embeddings.md).

The inline `profile` is the authorization/budget ceiling; the actual model profile is freshly read from
the configured database key on every inference. Supply explicit endpoint bindings
with provider, allowed authorities and permitted credential handles. Plain HTTP
is disabled unless `allow_loopback_http: true` explicitly permits a literal
loopback endpoint. Redirects and worker-selected destinations remain forbidden.

The `database_backend` object contains:

| Field | Required operator binding |
| --- | --- |
| `reads` | Schema-1 definition: actor, full scope, explicit database schema, allowed handles, configuration-key/profile map, timeout, and signed SQL/identity artifact/release paths, mounts and literal-address egress. |
| `roots` | Signing key IDs mapped to public key hex, expiry and revocation state. These validate actual component signatures/digests. |
| `config_key` | The single model-profile key served by this process. It must match its declared profile ceiling. |
| `key` | TLS Vault endpoint, KEK ID/version, CA PEM path, signed envelope-key artifact/release and exact scope/key/record binding with only `inspect` and `unwrap`. |
| `workload` | Protected assertion root/relative path, installed Vault JWT mount/role and maximum session lease. The operator owns assertion issuance/rotation. |

Protect the deployment, gateway token and identity/assertion files with the
documented private-file permissions. Keep secret values out of these ordinary
configuration fields. SQL credentials belong in the SQL provider's protected
binding; model credentials remain encrypted database records. Only the trusted
native resolver unwraps the selected value for the permitted outbound request.
Neither an administrator role, profile reference nor signing permission grants
runtime secret access.

Provision the versioned SQL statements and additive configuration migration
explicitly before starting this read-only process. It does not migrate databases
or grant administration. Use distinct operator/runtime policies and the
[rotation and recovery procedure](value-secrets-operations.md). Identity is checked
before profile and secret access; ciphertext-cache hits still check the primary
revision and obtain fresh Vault authority. Revocation, removal and outages fail
closed rather than selecting an inline profile, token file or old value.

The executable refuses legacy `credential_file`, `local_secret_project` and
`profile_config` bindings in schema 3. Schema 1/2 development descriptors retain
their existing behavior. Windows currently fails closed until its private-file
ACL path is qualified; SDK cross-platform compilation alone does not change that.

The reproducible real-service integration is
`tests/database_vault_protocol.rs` under `spikes/rig-p3`, using its explicit
ignored signed-workflow test and mandatory artifact/service environment variables.
See the [qualification record](../evidence/pr20-add/model-boundary/signed-database-rig.md)
for exact results and limits. No paid model service or production credential is
required by that test.

Text streaming requires `stream` in both the profile and deployment grants and
no credential reference in either the inline ceiling or resolved profile. Schema
3 refuses a credentialed streaming deployment explicitly. The signed result is a
bounded trace of ordered fragments and terminal usage/failure; the native SDK
also exposes an incremental sink. A failed trace retains partial text and does
not authorize a new inference. Disconnecting cancels pending/upstream work. See
the [executed streaming qualification](../evidence/pr20-add/model-boundary/streaming-signed.md).
