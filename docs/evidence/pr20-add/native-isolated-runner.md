# Native isolated runner admission

`fastgentic-distribution run-isolated-release-gate RUN_ID HEAD --assets DIRECTORY
--runner DIRECTORY --lima-home DIRECTORY --check-only` checks admission without
registering a runner. Omit `--check-only` only for the authorized final-main
production fixture. The qualified runner target remains native Apple Silicon
macOS with its existing isolated PostgreSQL/image VM.

The Rust launcher replaces the temporary Python launcher for future release
execution. It requires the exact current main push and publication workflow,
exactly one eligible queued production-fixture job, no registered repository
runner and no other eligible queued job. GitHub runs/jobs/runners are paginated
with an explicit bound. An incomplete tree response or still-open public-demo
acceptance brief blocks final stable admission. All three qualified production
assets must match their recorded digests before registration.

Runner configuration receives its short-lived registration token only through
the child environment. Runner execution uses a separate allowlisted environment,
private logs and cancellation-aware bounded owned process groups. The token is
not a command argument, diagnostic or persisted environment setting. The runner
is registered as ephemeral and executes one job. Runner exit never substitutes
for checking the actual GitHub job result.

Local isolated admission regression passed: exact-main acceptance, head movement,
non-push events, duplicate eligible jobs, mismatched labels and wrong job names.
The maintainer suite now has 26 passing tests, five explicit unit/tool ignores and
two separately ignored external integrations. This is not evidence that the new
launcher has executed a final production fixture: real runner registration and
execution remain pending final-main acceptance. Existing production gates and
qualified asset fixtures are preserved.

The read-only `--check-only` path was also exercised against branch run
49003022717 and its full `982e650…` head. The three real qualified asset digests
and GitHub API reads completed; admission rejected the non-main run with exit 1.
No runner registration was requested.

Production admission now uses the dedicated `fastgentic-release` label, together
with `self-hosted`, `macOS` and `ARM64`. The native launcher registers only that
custom label. The historical public CLI acceptance job retains `fastgentic-p3`
and cannot consume this ephemeral production runner. Generic queued jobs whose
labels would match still block admission. Tests cover this separation. No
PostgreSQL, image, digest, current-main or one-job qualification check is removed.
