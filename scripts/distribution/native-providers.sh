#!/usr/bin/env bash
# Shared document validation and inference adapters belong to the signed installation.
set -euo pipefail
triple=$(rustc -vV | sed -n "s/^host: //p")
case "$triple" in aarch64-apple-darwin|x86_64-unknown-linux-gnu) ;; *) exit 1 ;; esac
provider_home=$(mktemp -d "$RUNNER_TEMP/provider-rustup.XXXXXXXX")
export RUSTUP_HOME="$provider_home"
echo "FASTGENTIC_PROVIDER_RUSTUP_HOME=$RUSTUP_HOME" >> "$GITHUB_ENV"
rustup toolchain install nightly-2026-12-05 --profile minimal
manifest=spikes/rig-workers/Cargo.toml
cargo +nightly-2026-12-05 fetch --locked --target "$triple" --manifest-path "$manifest"
cargo +nightly-2026-12-05 build --release --locked --manifest-path "$manifest" --bin rig-adapter --features http-tls
cargo +nightly-2026-12-05 install --locked --git https://github.com/portable-markdown/pmd-rs.git --rev ef8fe5f44ce301546aeb056d36811d461955a784 --root "$RUNNER_TEMP/pmd" pmd-cli
mkdir -p target/native-providers
cp "$RUNNER_TEMP/pmd/bin/pmd" spikes/rig-workers/target/release/rig-adapter target/native-providers/
