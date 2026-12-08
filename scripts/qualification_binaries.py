"""Select an explicitly pinned binary for a retained integration test."""
import hashlib
import json
import os
from pathlib import Path


def binary(root, name):
    folder = os.environ.get("FASTGENTIC_FROZEN_BINARIES")
    pins = os.environ.get("FASTGENTIC_QUALIFICATION_PINS")
    if not folder and not pins:
        return root / "target/debug" / name
    if not folder or not pins:
        raise ValueError("set both the qualified binaries path and the digest manifest")
    path = Path(folder) / name
    with path.open("rb") as file:
        digest = hashlib.file_digest(file, "sha256").hexdigest()
    if digest != json.loads(Path(pins).read_bytes())[name]:
        raise ValueError("qualification binary mismatch: " + name)
    return path
