#!/usr/bin/env bash
# Install the current signed stable CLI outside the demo.
set -euo pipefail
base=$(mktemp -d "$RUNNER_TEMP/installed.XXXXXXXX")
curl -fsSL --retry 3 https://github.com/cargo-bins/cargo-binstall/releases/download/v1.29.0/cargo-binstall-x86_64-unknown-linux-musl.tgz -o "$base/binstall.tgz"
echo "c8e8f2b51819b8b58603d38419898a610b9e571182a3344afe5e728004c62609  $base/binstall.tgz" | sha256sum -c -
tar -xzf "$base/binstall.tgz" -C "$base" cargo-binstall
export PATH="$base:$PATH"
cargo binstall --no-confirm --only-signed --strategies crate-meta-data --install-path "$base" fastgentic
version=$(XDG_CACHE_HOME="$base/cache" "$base/fastgentic" --version)
echo "$version"
if [[ ! "$version" =~ ^fastgentic\ ([0-9]+\.[0-9]+\.[0-9]+)$ ]] ||
   [[ $(printf '%s\n' 0.5.2 "${BASH_REMATCH[1]}" | sort -V | head -n1) != 0.5.2 ]]; then
  echo "Portable examples require stable fastgentic 0.5.2 or later." >&2
  exit 1
fi
manifest=$(jq -er '[.demos[] | select(.id == env.FASTGENTIC_ONLY_DEMO)] | select(length == 1) | .[0].manifest' scripts/demos/catalog.json)
preflight=$(jq -r 'has("setup") or has("requires")' "$manifest")
if [[ "$preflight" == true ]]; then
  if ! XDG_CACHE_HOME="$base/cache" "$base/fastgentic" demo check-manifest "$manifest"; then
    echo "The installed CLI cannot verify this demo's runtime requirements. Wait for a compatible signed CLI." >&2
    exit 1
  fi
fi
shopt -s nullglob
roots=("$base"/cache/fastgentic/*/libexec/fastgentic)
[[ ${#roots[@]} == 1 ]]
lib=${roots[0]}
test -x "$lib/fastgentic-host"
test -x "$lib/fastgentic-compiler"
jq -n --arg h "$(sha256sum "$lib/fastgentic-host" | cut -d' ' -f1)" --arg c "$(sha256sum "$lib/fastgentic-compiler" | cut -d' ' -f1)" \
  '{schema_version:1,kind:"prepared-demo-runtime",platform:"linux-x86_64",binaries:{"fastgentic-host":$h,"fastgentic-compiler":$c}}' > "$base/runtime.json"
echo "$base" >> "$GITHUB_PATH"
printf 'FASTGENTIC_RELEASE_LIB=%s\nFASTGENTIC_QUALIFICATION_MANIFEST=%s\nFASTGENTIC_INSTALLED=%s\nFASTGENTIC_BIN=%s\n' \
  "$lib" "$base/runtime.json" "$lib/../../bin/fastgentic" "$base/fastgentic" >> "$GITHUB_ENV"
