# Configure infrastructure

A local project has one signed infrastructure WASM. Its registered profile composes execution storage and SQL using SQLite, filesystem-backed queue, secrets and artifacts, and the HTTP adapter. Build the profile with the public build command. Unknown selections fail validation. The default hello deployment exposes only the execution-store management binding to its private store identity. Additional provider routes require an explicit operator deployment.

The named operator deployment contains signed routes, trust roots, file and network grants, identity bindings and resource policy. Use `run --deployment PATH --identity ID` with a reviewed deployment. The project public map selects routes of the given application. Local IPC relies on Unix filesystem permissions. Each SQLite state directory requires exclusive ownership.

[Resource budgets](../examples/infrastructure/resource-policy.json) govern memory, tables, stores and tenant reservations. Fuel and invocation deadlines bound guest execution. Provider credentials are scoped to the relevant provider component. Production signing uses an explicit signing object in fastgentic.json with key_file, key_id, tenant and valid_until_unix_ms; trust public keys are installed separately. Store and protect the signing key outside the image and source tree.

The [profile catalogue](../deployment/profiles.json) pins local, cloud and sovereign compositions. The latter two select externally durable PostgreSQL. The [operator guide](../deployment/README.md) covers release activation, backup, wakeup and rollback. The public local builder ships the bundled local recipe; enterprise composition inputs are supplied through the qualified operator pipeline.
