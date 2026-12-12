# Portable SemVer notice paths

Website-only run `48997728580` at `4958feb` completed the real Rust source build,
Cited advice embedding/index preparation and all five public package builds.
The pre-upload inspection then rejected `+` in dependency notice paths such as
`notices/toml_edit-0.25.21+spec-1.1.0/LICENSE-MIT`. No packages were uploaded or
qualified by that failed run. The explicit failure cache save preserved
1,003,267,289 bytes of compiler/registry cache, excluding private factories,
cases and credentials.

Both publisher and native downloader now accept the portable `+` character.
Their existing traversal, hidden-file, backslash, colon, percent and NUL controls
remain enforced. Publisher paths share the native downloader's 240-byte bound.
Package versions and licence contents are retained without renaming.

Actual native Apple Silicon macOS, Cargo/rustc 1.97.0:

- All 21 native CLI tests passed with loopback fixture access (exit 0).
- All five publication tests, including real disposable-key signing, passed
  (exit 0).
- The actual prepared House Buying package passed the streaming inspection,
  including its real TOML dependency licences with SemVer build metadata
  (one explicit integration test, exit 0). This is a package-inspection result,
  not a new browser-journey or public GitHub acceptance result.

The full prepared website and public release gates still require successful runs.
