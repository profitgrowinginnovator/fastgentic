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
