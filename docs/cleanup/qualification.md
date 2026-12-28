# Post-cleanup qualification

Local implementation based on dc0e1afb, Node 24.18.0, Cargo 1.97.0,
Apple Silicon, 28 December 2026. No production, customer or hosted
configuration changed. [Original backlog](completion.md) IDs remain stable.

## S1 · Signed discovery and deployment settings

Passed the local four-package matrix. Extended the existing ignored CLI test
in src/operations/demo/discovery.rs instead of adding the proposed SDK
test. The comparison uses the same authenticated publication on disk and
through the loopback GitHub protocol. It compares the full description,
including schema, discovery scope and components. A newly written template
must exactly match the signed requirements and contain only null secret slots.
A valid unattended settings file passes. An undeclared field must fail with
the expected error. Each validation runs against a nonexistent install root
and must leave it absent. The subsequent real installation, remote copy and
offline cache are independently compared. The application package inputs are
the [four freshly built controls](README.md#installed-synthetic-journeys).

| Installation | Package version | Verified files | Test seconds |
|---|---|---:|---:|
| Network | 0.5.5 | 1,762 | 121.65 |
| Travel | 0.5.5 | 1,765 | 126.13 |
| Manual sale | 0.5.4 | 1,992 | 139.56 |
| Assisted sale | 0.5.9 | 2,030 | 160.06 |

Use a private test directory with the built package and its source descriptor.
For assisted only, set FASTGENTIC_TEST_OBJECTS and FASTGENTIC_TEST_SETTINGS
to the prepared local model objects and private Ollama configuration. Omit
FASTGENTIC_LOCAL_BROWSER for this focused check.

```sh
cargo test --locked --offline -j3 -p fastgentic --bin fastgentic operations::demo::settings
FASTGENTIC_PACKAGE="$PACKAGE" FASTGENTIC_DESCRIPTOR="$PWD/examples/$APP/demo.json" \
  cargo test --locked --offline -j3 -p fastgentic --bin fastgentic prepare_built_portable_package -- --ignored --nocapture
```

The four settings tests passed, including conditional provider inputs.
In a terminal with each disposable installed home and the full installation
pin from [the sample rows](installed.jsonl), the retained 0.5.5 CLI ran
`fastgentic demo prepare "cache:$APP@$PIN" --validate-only` without --yes
or --non-interactive. All four returned valid. Only the assisted case
prompted for inference. Choosing ollama required no hosted credential.
See [shared evidence](../evidence/PR-PC-15.5.md) for the optional hosted
route and the [domain evidence](../evidence/PR-PC-16.md) for published
journeys. Loopback covers transport behavior. It does not establish hosted
availability of a new release. No external inference was requested.

## H1 · Original paths and handoff

[Repair and historical gate cross-check](../evidence/PR-PC-17.md#h1--historical-sale-acceptance-cross-check-28-december-2026).
The inventory and its recovery rehearsal passed. The two retirement
regression tests passed with `node --test scripts/orchestration/retirements.test.mjs`.
This closes the inventory task only. No additional SQL retirement is approved.

## S2, S3 and H8 · SQLite recovery and scope

Extended the existing installed gateway check to use two authenticated
namespaces. The test denies a mismatched migration pin and an operator with
no migration grants. Granting only the first plan leaves its schema committed
at version one and the second schema absent. The gateway creates no invitation
file or token. Restoring the second grant and restarting gives one version-one
entry per namespace, a reader invitation and no operator invitation. Passed
in 72.05 seconds using the existing exact pinned guest
`a8e7f74d599377f00b7a69651d115b0572b0c77991bc18bda2b1fc7381c17189`.
Run the built CLI test binary from the directory containing that historical
fixture with loopback available.

```sh
cargo test --locked --offline -j3 -p fastgentic --bin fastgentic --no-run
"$TEST_BINARY" installed_gateway_withholds_invitations_until_migrations_commit --ignored --nocapture
```

Separately, in the isolated worktree the existing records tests used the
actual webchat SQLite provider
`7864bd61dffbaeab209e9b91b869c5b63ef45f35375df66573ced895e9649cdf`
at their fixture location target/pc155-guests/wasm32-wasip3/release/sqlite-provider.wasm.
Keep the two fixture roots separate. The installed gateway test pins its
own historical digest.

```sh
cargo test --offline --locked -j3 -p fastgentic-compiler --test records_catalog -- --ignored --exact sqlite_migration_recovery case_membership_and_active_uniqueness sqlite_reservation_and_history --nocapture --test-threads=1
```

Three passed in 337.89 seconds. Conflicting partial index creation rolled back,
grant removal denied the retry, dry run preserved old state and replay reached
version three without a second migration. Scoped assignment and reservation
races had one winner. Release allowed a successor. Cross-case reads, revoked
access and stale revisions failed. Reassembly preserved ordered signed history.
The [prior provider results](../evidence/PR-PC-15.5.md) cover PostgreSQL too.
No PostgreSQL run here. These tests do not verify every installed domain
projection, the complete outbox after an interrupted application upgrade or
an old waiting execution through rollback. Keep those checks open.

Formatting, strict Clippy and the CLI suite passed on the test changes.
`cargo fmt --all --check`, `cargo clippy --locked --offline -j3 -p fastgentic --bin fastgentic --tests -- -D warnings`
and `cargo test --locked --offline -j3 -p fastgentic --bin fastgentic`
reported 90 ordinary CLI tests passed, five opt-in cases ignored by default.
The package and gateway cases above ran explicitly.
