# Local infrastructure profile

To put and retrieve the digest of a sample artifact using the public CLI, follow the [infrastructure example](../README.md#sign-and-run-an-infrastructure-profile).

The profiles here exercise provider bindings from source. For an application with a [version 2 descriptor](../../docs/operations/self-describing-demos.md), choose the provider in the generated settings document. A provider profile remains an operator input. Keep its credentials and store locations out of the application publication.

To build profiles for operator packaging, use the qualified toolchain.

```sh
node examples/build.mjs infrastructure
```

Use an operator-owned Ed25519 PEM outside the bundle. Replace the key path and expiry with your release policy. The packager requires a new output directory and verifies the composed digest against its lock. The following example binds just the artifact service from the signed infrastructure.

```sh
fastgentic package-profile --component target/pr-05/local.wasm \
  --lock target/pr-05/local.lock.json --bindings examples/infrastructure/artifact-binding.json \
  --signing-key "$SIGNING_KEY" --key-id local --tenant local --expiry-ms "$EXPIRY_MS" \
  --output target/local-package
mkdir target/local-package/data
```

The directory paths in the bindings are relative to the deployment file. Create each mounted directory before starting the host. Keep the SQL statement catalogue and signing keys for the secrets provider in separate read-only mounts. The HTTP route requires an exact loopback listen address, the SHA-256 digest of a bearer credential, and invoke grants for the intended target. The local HTTP response is bounded to one request per adapter invocation. Protect the operator-owned deployment file and authorize callers before selecting an identity.

The queue retains acknowledged message IDs and payloads for idempotency. It exposes enqueue, next, receive and ack. Next selects the lexicographically smallest pending ID. Duplicate delivery is permitted until ack. The artifact store addresses immutable bytes by SHA-256. The sharded provider can read existing flat files and writes new bytes under their digest prefix.
