# Packaging the public CLI

Run these commands on the release checkout after qualifying both platform archives and their native binary digests against the reviewed lockfile. The packager checks both release inventories. The kernel stays a private workspace crate. The public Cargo package contains a small launcher and pins the SHA-256 of each complete platform payload.

With an Ed25519 Minisign public key in RELEASE_PUBLIC_KEY and its signing key accessible to the authorised signer, stage a new directory:

```sh
python3 scripts/binstall/prepare.py --macos-arm64 "$MAC_ARCHIVE" --linux-amd64 "$LINUX_ARCHIVE" --public-key "$RELEASE_PUBLIC_KEY" --out dist/binstall
for asset in dist/binstall/fastgentic-*; do
  minisign -S -s "$RELEASE_SECRET_KEY" -m "$asset" -x "$asset.sig" || exit 1
done
cargo package --manifest-path dist/binstall/crate/Cargo.toml
```

Run `python3 scripts/binstall/check.py dist/binstall` on Apple Silicon macOS and x86-64 GNU/Linux. It uses a local HTTP server for cargo-binstall and requires a verified signature. After shutdown, the installed executable runs doctor, initializes the bundled PR-15 travel project, tests both fares, invokes the signed component and verifies a lossless export/rebuild. Binstall packages include the qualified private tools. A Cargo source install fetches the pinned payload on first use.

After release approval, attach both executables and their .sig files to the GitHub release tagged vVERSION and verify their public URLs. Publish the generated crate with `cargo publish --manifest-path dist/binstall/crate/Cargo.toml`. Verify `cargo binstall --only-signed fastgentic` in a fresh environment. Keep the signing key outside the checkout.

The first release uses the platform hashes in [v0.1.0.json](v0.1.0.json) and the Ed25519 key in [release.pub](release.pub). Give the archive builder the hash file with `--release-pins` and the three compiled executables with `--native-dir`. The packager checks the release pins before staging an archive for this signer.

On the release Mac, run `scripts/binstall/sign-keychain.sh dist/binstall` to sign and verify both assets. Minisign 2 requires explicit Ed25519 key generation for cargo-binstall compatibility.

## Releases from main

The Publish Fastgentic workflow builds macOS, Windows (MSVC), and GNU/Linux binaries for x86-64 and ARM64 on native runners. Each runner invokes the packaged CLI to build and test the travel application. All six jobs must pass before the publisher signs the binaries, publishes a GitHub release, verifies its public downloads and publishes the matching Cargo package.

The patch number is the first-parent commit count on main. This gives each push a stable version and lets a failed job retry the same commit. Keep main protected against force pushes. The workflow retains the two frozen host/compiler pairs and portable P3 components from the checksum-pinned v0.1.0 payload. Changes to these inputs require a reviewed qualification update.

### One-time setup for the release owner

1. In GitHub, create the **release** Actions environment. Restrict its deployment branches to **main**. Set the environment secret **MINISIGN_SECRET_KEY** to the release signing key matching scripts/binstall/release.pub in Minisign's native two-line secret-key format. The non-interactive signer requires a passwordless key. Transfer the key using a secure credential manager and standard input. Avoid shell arguments, workflow logs and repository files.
2. On crates.io, open the **fastgentic** crate's settings and add a GitHub trusted publisher for owner **profitgrowinginnovator**, repository **fastgentic**, workflow **publish-main.yml**, environment **release**. The workflow exchanges its GitHub OIDC identity for a short-lived publishing token.
3. Merge through a pull request. The release appears under the version assigned to that main commit. Install with `cargo binstall --only-signed fastgentic`. Python 3.11+ and OpenSSL with Ed25519 support must be on PATH.


The release signer accepts the complete two-line Minisign secret key and the hexadecimal representation returned by macOS Keychain. A public key, filename or Keychain item name cannot sign a release. An operator recovering a verified download of all six main-build artifacts can sign on the Mac holding the release identity with `python3 scripts/distribution/sign.py --keychain dist/main 0.2.0`. It verifies each signature against the repository release public key. A Windows debug-symbol file is excluded from publication.
