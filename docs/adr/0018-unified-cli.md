# ADR-0018 Public CLI and private release assets

PR-13 replaces the root Hello World executable. The qualified native host and compiler have independent digest and dependency gates. The compiler already performs WAC composition and the host already verifies releases and dispatches durable invocations. Adding deployment and authoring dependencies to either executable would change that trusted boundary.

The release exposes one Rust CLI in bin. It resolves private binaries, tools, registry, components and Python orchestration relative to its installation. Inspection reuses the kernel signature verifier and the component definition export. Builds reuse the compiler, signing uses Ed25519, local serving uses a project-owned socket, and portable offline packaging reuses the PR-11 bundle format. A generated project owns its development trust and SQLite state.

The cloud image has a separate ingress process and one Linux native host, signed application and signed infrastructure. Operations trust, limits, authenticated network ingress and an external execution store are explicit. A candidate only becomes eligible for promotion after end-to-end qualification. This decision adds no kernel extension points. macOS and Linux native binaries have separate digests. Infrastructure for live rollout remains an operator dependency. [Evidence](../evidence/PR-13.md)
