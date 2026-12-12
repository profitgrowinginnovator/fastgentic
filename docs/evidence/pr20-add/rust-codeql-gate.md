# Rust CodeQL publication gate

The compiled `fastgentic-distribution wait-codeql` command replaces the Python
poller. It still requires `/language:rust` for the exact `GITHUB_SHA` on main,
blocks errored or malformed results, bounds each GitHub subprocess to 60 seconds
and waits at most 20 minutes for the upload. It does not disable CodeQL, remove
Rust from scanning or accept another language/commit's successful analysis.

On 2026-12-12, the real read-only GitHub check passed (exit 0):

```text
GITHUB_REPOSITORY=profitgrowinginnovator/fastgentic GITHUB_SHA=04620662bcd86514a594c7c0b0dbceaa9b116a8de873a8765e39c6921564c0cc target/debug/fastgentic-distribution wait-codeql
{"analysis":2382146774,"commit":"04620662bcd86514a594c7c0b0dbceaa9b116a8de873a8765e39c6921564c0cc","rust_codeql":"success"}
```

The unit test rejects another commit, another language and an errored Rust upload,
and accepts the exact successful Rust analysis. This historical-main check does
not establish a CodeQL pass for subsequent release-repair commits.
