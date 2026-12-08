#!/usr/bin/env bash
# Sign the two staged binaries using the macOS login Keychain.
set -euo pipefail
out=${1:?usage: sign-keychain.sh STAGING_DIRECTORY}
public=$(dirname "$0")/release.pub
python3 - "$out" "$public" <<'PY'
import base64
import binascii
from pathlib import Path
import subprocess
import sys
import tempfile

out, public = map(Path, sys.argv[1:])
result = subprocess.run([
    "security", "find-generic-password", "-s", "org.fastgentic.release.minisign",
    "-a", "v1-ed25519", "-w",
], stdout=subprocess.PIPE)
if result.returncode:
    sys.exit(f"Keychain lookup failed (exit {result.returncode}). Unlock your login Keychain and allow the lookup.")
key = result.stdout.strip()
# security(1) can print multiline item data as hexadecimal.
if not key.startswith(b"untrusted comment:"):
    try:
        key = bytes.fromhex(key.decode("ascii")).strip()
    except (ValueError, UnicodeError):
        sys.exit("Keychain returned an unrecognized representation for the Minisign key.")
lines = key.splitlines()
try:
    valid = (len(lines) == 2 and lines[0].startswith(b"untrusted comment:")
             and base64.b64decode(lines[1], validate=True).startswith(b"Ed"))
except binascii.Error:
    valid = False
if not valid:
    sys.exit("The selected Keychain item does not contain a Minisign Ed25519 secret key.")
with tempfile.TemporaryDirectory(dir=out) as tmp:
    for target in ("aarch64-apple-darwin", "x86_64-unknown-linux-gnu"):
        asset = out / ("fastgentic-" + target)
        signature = Path(tmp) / (asset.name + ".sig")
        subprocess.run(["minisign", "-S", "-s", "/dev/stdin", "-m", asset, "-x", signature],
                       input=key + b"\n", check=True)
        subprocess.run(["minisign", "-V", "-p", public, "-m", asset, "-x", signature], check=True)
    for signature in Path(tmp).iterdir():
        signature.replace(out / signature.name)
PY
