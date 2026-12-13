# crates.io metadata and already-published release verification

The stable workflow's third 0.3.0 attempt passed signature checks and OIDC, then
failed at an unauthenticated crates.io metadata GET with HTTP 403. The request
now identifies the release client with a descriptive User-Agent. No additional
GitHub secret or registry token is needed for this public metadata endpoint.

Fastgentic 0.3.0 is already published on GitHub and crates.io. Re-running a
publisher repair must not rebuild the product or move its immutable tag.
The version job now checks an existing stable release's source. Only exact
publisher/workflow/guard/repair-record paths may differ; any product, manifest,
README, dependency, signing key or qualification-policy change is refused for
the existing version. Dirty tracked checkouts and mutable/short revisions are
also refused. New versions still run the original native, website, production,
packaging, signing and OIDC publication gates. Explicit qualification/replay
dispatches retain their original behavior.

For an admitted publisher-only repair, the job downloads the already-public
assets, verifies all signatures, packages/inspects the exact source crate,
performs twelve signed Binstall installations and two native doctors, then
compares the generated crate checksum with public crates.io metadata. Only then
does it mark the existing release verified and skip product rebuild/publication.
This path has read-only GitHub permissions, no signing secret and no OIDC token;
it cannot upload a crate, re-sign assets or change a release/tag. It does not
claim a new source commit was runtime-qualified. Changed functionality without
a new Cargo version fails early on main instead of failing after a full build.

Actual local validation, Rust/Cargo 1.97.0 on Apple Silicon macOS, exit 0:

- Native guard tests: 3 passed, including actual Git commits, a dirty checkout,
  changed product source, immutable revision and exact-path admission.
- Maintainer unit tests: 31 passed, 6 ignored; two separately declared integration
  entrypoints remained ignored and are not reported as passes.
- Maintainer all-target Clippy with warnings denied, formatting and actionlint.
- Read-only public 0.3.0 verification: all twelve signature/Binstall installs and
  both native doctors passed; crates.io returned 200 and the generated crate
  matched checksum `3a02966324966c12024b0ba1fe68a122ca6f9332db8c4c25238c94659855162d`.
  The public release source remains
  `7513c42a8db8101ea19f8cfaa962416015791267e050fd666f77e4fa7a231154`.

```sh
rustc --edition=2024 --test -D warnings scripts/distribution/check-published-source.rs -o /tmp/check-published-source-tests
/tmp/check-published-source-tests
cargo test --locked --offline -p fastgentic-distribution
cargo clippy --locked --offline -p fastgentic-distribution --all-targets -- -D warnings
# dist/main contains the twelve original public files; pinned Binstall is on PATH.
FASTGENTIC_VERIFY_PUBLISHED_REGISTRY=1 target/debug/fastgentic-distribution publish 0.3.0 --prepare-only
```

Development maintainer checks used `CARGO_INCREMENTAL=0`,
`CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`, `CARGO_BUILD_JOBS=2`.
Hosted results belong to the exact subsequent PR/main heads and must be checked
separately. The original failed run remains historical; this repair does not
rewrite its result or republish the already-existing version.

[Native guard results](registry-client-tests.log).

## Published demo quickstart repair, 2026-12-13

The five README prepare commands now select `v0.3.0`, whose signed snapshots
exist, rather than a moving maintenance head without publications. Actual
installed Fastgentic 0.3.0 preparations passed for Network Desk, Travel and House
Buying at `7513c42a8db8101ea19f8cfaa962416015791267e050fd666f77e4fa7a231154`.
No fresh browser journey or new release is claimed by this documentation repair.

An existing crates.io archive includes its original README. Read-only release
verification now accepts `FASTGENTIC_VERIFY_PUBLISHED_SOURCE` as a complete
immutable Git SHA, reads only that commit's README, and still compares the whole
generated crate checksum against crates.io. The override is rejected for actual
publication. The release admission helper permits exactly the README and setup
guide as documentation changes; runtime, dependency, signing-key and manifest
changes remain rejected. It does not authorize republishing changed package bytes.

Validation: release admission tests 3/3; distribution tests 32 passed, 6 unit
integration prerequisites ignored plus 2 separate external fixture tests ignored;
Clippy all targets with `-D warnings`, formatting and Actionlint passed. Actual
read-only verification of all six native installers, both manifests with pinned
Binstall 1.29.0, native doctor and the original crates.io package checksum passed
with exit 0. The ambient older local Binstall first rejected the manifest's
`{bin}` template; the workflow-pinned tool passed without changing user tools.
Raw logs are retained under `/private/tmp/fastgentic-demo-quickstart-*`.
