# Validated structured model output

The source-checkout native adapter can return JSON validated against an
operator-installed schema. This path uses genuine Rig completions and local
validation. It does not claim that the upstream provider enforces the schema.

Build `rig-adapter` from this checkout with the `http-tls` or `signed-database`
feature. For a local-development schema 1/2 or signed-database schema 3 deployment, add `structured` to both
the profile's declared capabilities and the deployment's permitted capabilities.
Install named schemas in the private deployment descriptor:

```json
{
  "structured_schemas": {
    "approval": {
      "type": "object",
      "properties": {"approved": {"type": "boolean"}},
      "required": ["approved"],
      "additionalProperties": false
    }
  }
}
```

This is a fragment of the deployment, not a complete runnable descriptor. Keep
the existing endpoint, actor, scope, private token and scoped secret bindings.
Schemas are compiled before the service starts. At most 16 schemas are accepted,
with 16 KiB per definition, 128 KiB total, bounded nesting and node counts. Remote
references, dynamic references, regular expressions and format hooks are refused.
Workers cannot submit or replace schema definitions.

A signed worker selects `operation: "structured"`, a named `profile`, a
`schema_binding`, its prompt and output-token budget in the version-1 request.
Its grants must include `model:structured`, `model:profile:PROFILE` and
`model:schema:SCHEMA`, alongside the ordinary invocation, filesystem and exact
loopback network grants. The carrier's private binding must also list the schema
in `schemas`. Structured permission does not require or grant chat permission.
The native service receives identity from the signed carrier and rejects foreign
actors, scopes and uninstalled schemas before profile or credential lookup.

The adapter adds the trusted schema to the completion instruction and validates
the final JSON locally. A successful reply contains `value`, schema/profile/model
identity and reported usage. Invalid output produces `kind: "invalid-output"`
with usage retained and no raw model text. It does not cause another inference.
A known pre-dispatch rejection is distinct from an uncertain dispatched effect;
transport uncertainty is never permission to retry automatically.

This path is qualified with a controlled OpenAI-compatible provider through the
real signed P3 worker/carrier, separate native process and SQLite execution
journal. The existing native convenience validator also exercises genuine Rig
Ollama conversion. Neither is a live paid-provider qualification. Schema 3 also qualifies
the same operation through real signed SQL/OIDC/Vault providers, fresh profile
and credential rotation, and the actual standalone native process. This is a
local production-style fixture, not a live cloud deployment. Public CLI
packaging, prepared demo migration, streaming, tool effects, continuations and
embeddings remain in addendum 5.
