# Separate worker identities for signed delivery

Run the existing timer test with the pinned PC-15 registry, the audited
SQLite test guest and the qualified compiler tools. The test checks
the registry against crates/events/tests/schedules/current.sha256 and
verifies the guest digest before dispatch. It uses fixture signing keys,
two synthetic warehouse requests and no model endpoint.

```sh
export FASTGENTIC_TEST_REGISTRY="$PWD/target/pc15/registry155"
cargo test --locked -p fastgentic-events --test schedules -- --ignored --exact current_signed_timer --nocapture
```

Set P3_DEV_ROOT to the directory containing wac/bin/wac (0.12.0) and
wasm-tools-1.264.0-aarch64-macos/wasm-tools. The SQLite guest is
target/pc155-guests/wasm32-wasip3/release/sqlite-provider.wasm with SHA-256
`a8e7f74d599377f00b7a69651d115b0572b0c77991bc18bda2b1fc7381c17189`.
The worker WASM digest was
`c8e87b50bbd752c82ff2752b3d7ada308e890d82e2738d7b5c0b2c86b6371064`.

The operator can schedule both subscriptions. Each consumer can consume
only its own subscription. The worker identities cannot issue a tick.
The test reopens the journal before delivery, rejects a duplicate tick
and reads the execution store to match each event ID to its consumer.
Both model requests must return an unavailable rejection. The separate
sale review remains pending with zero decisions.

This covers service identity separation in the existing scheduler.
The earlier SQLite fixture has no case activation. A production sale
still needs authenticated task delivery, original document verification,
a current generation check at reservation and submission, and successful
scoped inference. The scheduler test alone cannot establish those claims.
