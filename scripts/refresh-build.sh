#!/bin/sh
# Use the repository toolchain for native builds and the qualified SDK for P3.
set -eu
cd "$(dirname "$0")/.."
cargo update
for arg in "$@" "${CARGO_BUILD_TARGET:-}"; do
    case "$arg" in
        wasm32-wasip3|--target=wasm32-wasip3)
            exec python3 scripts/cargo-v4.py build --locked "$@"
            ;;
    esac
done
exec cargo build --locked "$@"
