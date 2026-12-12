"""Fail before expensive builds if the existing release signing identity is unusable."""
import os
from pathlib import Path
import subprocess
import tempfile

from sign import ROOT, key_bytes


def check(key, public):
    with tempfile.TemporaryDirectory(prefix="fastgentic-signing-check-") as temporary:
        stage = Path(temporary)
        secret = stage / "key"
        secret.touch(mode=0o600)
        secret.write_bytes(key)
        message = stage / "message"
        message.write_bytes(b"Fastgentic existing release identity preflight\n")
        signature = stage / "signature"
        for command in (
            ["minisign", "-S", "-s", str(secret), "-m", str(message), "-x", str(signature)],
            ["minisign", "-V", "-p", str(public), "-m", str(message), "-x", str(signature)],
        ):
            result = subprocess.run(command, capture_output=True, timeout=30)
            if result.returncode:
                raise ValueError("release signing identity failed verification against the provisioned public root")


if __name__ == "__main__":
    check(key_bytes(os.environ.pop("MINISIGN_SECRET_KEY", "").encode()),
          ROOT / "scripts/binstall/release.pub")
    print("Existing release signing identity verified; secret not displayed.")
