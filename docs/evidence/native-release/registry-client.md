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
