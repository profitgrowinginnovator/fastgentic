# ADR 0028: migrate release qualification incrementally to native Rust

Status: executable migration in progress under the release-repair bundle.

The user requires project-owned CLI, deployment, release and demo qualification
orchestration in Rust. Keep existing functioning paths until a compiled replacement
has passed the corresponding real integration. Do not move Python helpers elsewhere
or weaken signature, digest, native-execution, real-model, WASM or production gates.

The maintainer-only `crates/distribution` executable now provides the installed
service check, signing preflight, signing, exact Rust CodeQL gate, website journey
orchestration, payload/image inspection and Linux metadata/state assertions. It is
not installed beside the public CLI. Compile the signing command without release
credentials; only its later native execution receives the key. Existing Minisign
Ed25519 trust and verification are retained. A native signing utility is publisher
tooling, not an end-user prerequisite for cargo-binstall installation.

The website runner preserves every declared consumer/browser assertion, real
worker/model startup, full House Buying completion path and ordinary website
restart. It owns process groups, handles native cancellation, bounds waits and
reports fixed diagnostic categories without exporting private service logs. Browser
JavaScript remains browser tooling; Rust does not make browser or model failures
impossible. The actual Travel journey, SIGINT/SIGTERM cleanup and full fresh House
Buying journey passed before switching its CI caller.

The payload gate uses pure Rust Ruff parser/AST 0.0.22 (MIT), pinned after compilation
with Rust 1.97. It is a syntax parser, not a Python interpreter. Ruff 0.0.24 requires
Rust 1.98, so it is not used to change the frozen toolchain. The first candidate,
RustPython parser 0.4.0, introduced six unmaintained Unicode dependencies; it was
replaced before commit. Existing filename, shebang, bytecode-header, CPython ABI,
renamed-source, nested ZIP/gzip/tar, symlink-target, hidden-image-layer and exact
embedded-archive checks remain. New syntax/encoding fixtures and conservative
statement checks avoid accepting renamed source just because whole-file syntax
is newer than the parser. Licences and frontend JavaScript remain accepted.

Inspection bounds each member/root payload to 512 MiB, expanded content to 2 GiB
and nested archives to six levels. Docker-save members are spooled under opaque
temporary names and layers scanned in sequence, rather than loading the whole
image into memory or extracting untrusted archive paths. Metadata reads are
bounded. The actual qualified main installer payload (174,569,698 expanded bytes)
and pinned distroless Docker-save base (26,758,708 expanded bytes) passed. Neither
fixture result alone establishes final Linux image execution; that gate still runs.

The Linux scratch-container harness now calls Rust for image inspection, OCI
release identity and read-only original/restored SQLite counts. Its existing Bash
Docker/strace plumbing remains pending migration. Native build jobs no longer set
up or execute Python. Historical Python counterparts remain for reference. Other
active publisher/toolchain/bootstrap/production helpers still require qualified
Rust replacements; this ADR does not represent the entire release migration as done.

Compilation caches contain registry data and compiled outputs only. Restore them
before native unit checks and save them explicitly before later qualification can
fail. Cargo rebuilds changed inputs; no restored output is a test pass. The next
stage split must retain public build artifacts and explicit source/build/test
fingerprints so independently qualified results can survive unrelated publisher
repairs. Public package caches must not silently substitute for qualification.
No cached private cases, keys, tokens or credential-bearing homes are permitted.
