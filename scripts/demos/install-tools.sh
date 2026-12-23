#!/usr/bin/env bash
# Pinned native test prerequisite. Never copy it into demo objects.
set -euo pipefail
[[ "$1" == journey ]]
tools=$(target/debug/fastgentic-distribution demo-tools)
jq -e '(.models|type)=="boolean" and .bun==false' <<<"$tools" >/dev/null
jq -e '.models' <<<"$tools" >/dev/null || exit 0
[[ "$(uname -sm)" == 'Linux x86_64' ]]
root=$(mktemp -d "$RUNNER_TEMP/model-server.XXXXXXXX")
curl -fsSL --retry 3 https://github.com/ollama/ollama/releases/download/v0.40.21/ollama-linux-amd64.tar.zst -o "$RUNNER_TEMP/ollama.tar.zst"
echo "cd138f8e33433ad7d5c227859e7dc04f6333e69fb1ad1729da5d972602064d7b  $RUNNER_TEMP/ollama.tar.zst" | sha256sum -c -
tar --zstd -xf "$RUNNER_TEMP/ollama.tar.zst" -C "$root"
test -x "$root/bin/ollama"
test -d "$root/lib/ollama"
echo "$root/bin" >> "$GITHUB_PATH"
