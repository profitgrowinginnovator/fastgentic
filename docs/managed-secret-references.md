# Managed value-secret reference contract

`fastgentic.managed-value-secret@1` is a separately versioned native credential
resolver interface. It is distinct from encrypted database envelopes,
`fastgentic.envelope-key@1`, and Ed25519 signing. No OS keychain or managed-store
provider is implemented or advertised by this bundle. Database-backed value
secrets remain the implemented non-development backend.

An operator-owned binding associates one scoped runtime handle with:

```json
{
  "schema_version": 1,
  "scope": {
    "project": "example", "environment": "production",
    "application": "assistant", "tenant": "example"
  },
  "handle": "model-key",
  "store_binding": "operator-keychain",
  "reference": "opaque-provider-item-reference",
  "version": "opaque-provider-item-version"
}
```

The binding contains no value. Scope and handle follow the existing identifier
rules; the reference and version are opaque UTF-8 strings, respectively bounded
to 1,024 and 256 bytes, without control characters. Neither can select a file,
executable, URL, account or store outside the separately installed store binding.
They are omitted from ordinary discovery, list projections and diagnostics.

The sole request is `{ "schema_version": 1, "operation": "resolve",
"handle": "model-key" }`. Trusted native deployment code supplies the verified
actor, full scope, current identity lease and independently authorized runtime
handle grant. The caller cannot supply or override that context or the reference.
The resolver checks both the Fastgentic grant and current managed-store access
before disclosure, including on any cached lookup. Administrator, envelope-key
and signing permissions do not imply resolve authority.

A successful native-only result contains the exact handle/scope, observed opaque
version, and a zeroizing byte buffer of at most 16 KiB. It must match a pinned
version when one is bound. No value, native store handle or internal credential
may enter application replies, effect journals, configuration rows, traces or
exception text. Consumers may use the result only for the authorized outbound
provider operation and must discard it afterward. No plaintext cache or offline
stale fallback is authorized by version 1 of this interface.

Typed failures are `denied`, `missing`, `version-conflict`, `authentication`,
`unavailable`, `timeout`, `exhausted`, `invalid-reference` and
`unsupported-provider`. Each operation has a caller-supplied absolute deadline
and cancellation; implementations cannot silently retry login or external
effects. An unavailable/revoked store must not restore a previous version or
fall back to an encrypted database copy, environment variable or token file.

Selecting this contract requires an installed and qualified provider. Until one
exists, managed-store selection is unsupported. Current model secret references
accept only the existing scoped named-value form and reject additional managed
store fields. Nothing automatically imports a managed secret into the database.
A future import would require a separate explicit operator operation, new value
version and ordinary transactional authorization/audit; it cannot be a resolver
side effect.
