#!/usr/bin/env bash
# Install the two source-build prerequisites under the Fastgentic development directory.
set -euo pipefail
umask 077
cd "$(dirname "$0")/.."
[[ "$(uname -sm)" == "Darwin arm64" ]] || { echo "The qualified source build requires Apple Silicon macOS." >&2; exit 2; }
dev=${P3_DEV_ROOT:-"$HOME/.cache/fastgentic/p3-dev"}
mkdir -p "$dev"
archive=wasi-sdk-34.0-arm64-macos.tar.gz
url=$(node -p "require('./spikes/p3/toolchain/artifacts.json').find(x=>x.name==='$archive').url")
digest=$(node -p "require('./spikes/p3/toolchain/artifacts.json').find(x=>x.name==='$archive').sha256")
stage=$(mktemp -d "$dev/.sdk-XXXXXX")
trap 'rm -rf "$stage"' EXIT
if [[ ! -e "$dev/wasi-sdk-34.0-arm64-macos" ]]; then
  curl --fail --location --proto '=https' --proto-redir '=https' --max-time 300 "$url" -o "$stage/$archive"
  (cd "$stage" && echo "$digest  $archive" | shasum -a 256 -c -)
  tar xzf "$stage/$archive" -C "$stage"
  mv "$stage/wasi-sdk-34.0-arm64-macos" "$dev/"
fi
export RUSTUP_HOME="$dev/rustup"
rustup toolchain install nightly-2026-12-05-aarch64-apple-darwin --profile minimal --target wasm32-wasip3
