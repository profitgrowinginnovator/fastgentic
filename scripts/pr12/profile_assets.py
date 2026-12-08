"""Locations and digests shared by the profile packager and demo runner."""
import hashlib
import json
import os
from pathlib import Path

root = Path(__file__).resolve().parents[2]
out = root / "target/pr-12"
example = root / "examples/network"
native = root / "target/pr-11/runtime"
pins = json.loads((root / "docs/evidence/pr-11/runtime.json").read_bytes())["binaries"]

if platform := os.environ.get("FASTGENTIC_MOBILE_PLATFORM"):
    native = root / "target/pr-14/runtime"
    released = json.loads((root / "scripts/binstall/v0.1.0.json").read_bytes())["platforms"][platform]
    pins = {program: released[program] for program in ("fastgentic-host", "fastgentic-compiler")}


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def write(path, v):
    path.write_text(json.dumps(v, indent=2) + "\n")
