#!/usr/bin/env bash
# GitHub-hosted and isolated Apple Silicon jobs use identical pinned archives.
set -euo pipefail
case "$1" in build|journey) ;; *) exit 2 ;; esac
tools=$(target/debug/fastgentic-distribution demo-tools)
jq -e '(.bun|type)=="boolean" and (.models|type)=="boolean"' <<<"$tools" >/dev/null
echo "Optional demo tools for $1: $tools"
mkdir -p "$RUNNER_TEMP/demo-tools"
if [[ "$1" == build ]] && jq -e '.bun' <<<"$tools" >/dev/null; then
  curl -fL --retry 3 https://github.com/oven-sh/bun/releases/download/bun-v1.4.5/bun-darwin-aarch64.zip -o "$RUNNER_TEMP/bun.zip"
  echo "b5d6bc2e13caf14e57c89661e89efd073ff16165b41bfe43882616410609cd10  $RUNNER_TEMP/bun.zip" | shasum -a 256 -c -
  unzip -q "$RUNNER_TEMP/bun.zip" -d "$RUNNER_TEMP/demo-tools"
  curl -fL --retry 3 https://raw.githubusercontent.com/oven-sh/bun/bun-v1.4.5/LICENSE.md -o "$RUNNER_TEMP/demo-tools/BUN-LICENSE.md"
  echo "362fe32c954ec829240bd7429c53d705eef08c6bfa45ffc2d02005f857cba4dd  $RUNNER_TEMP/demo-tools/BUN-LICENSE.md" | shasum -a 256 -c -
fi
if jq -e '.models' <<<"$tools" >/dev/null; then
  curl -fL --retry 3 https://github.com/ollama/ollama/releases/download/v0.40.21/ollama-darwin.tgz -o "$RUNNER_TEMP/ollama.tgz"
  echo "f6eb3742fafa6ed9bfe337ddcb8047a4fc369bb75f4eb4097761624e19c012ac  $RUNNER_TEMP/ollama.tgz" | shasum -a 256 -c -
  tar -xzf "$RUNNER_TEMP/ollama.tgz" -C "$RUNNER_TEMP/demo-tools"
  ollama=$(find "$RUNNER_TEMP/demo-tools" -type f -name ollama | head -1)
  test -n "$ollama"
  echo "$(dirname "$ollama")" >> "$GITHUB_PATH"
fi
