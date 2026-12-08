"""Sign only the public release assets using the existing Minisign identity."""
import argparse
import base64
import binascii
import os
from pathlib import Path
import subprocess
import tempfile

from publish import ROOT, TARGETS


def key_bytes(raw):
    raw = raw.strip()
    if not raw.startswith(b"untrusted comment:"):
        try:
            raw = bytes.fromhex(raw.decode("ascii")).strip()
        except (UnicodeError, ValueError):
            raise ValueError("expected the two-line Minisign secret key or its Keychain hexadecimal representation") from None
    lines = raw.splitlines()
    try:
        packet = base64.b64decode(lines[1], validate=True) if len(lines) == 2 else b""
        valid = len(lines) == 2 and lines[0].startswith(b"untrusted comment:") and len(packet) == 158 and packet[:2] == b"Ed"
    except binascii.Error:
        valid = False
    if not valid:
        raise ValueError("provision MINISIGN_SECRET_KEY in the release environment with the complete Minisign key")
    return b"\n".join(lines) + b"\n"


def sign(directory, version, key, public):
    names = ["fastgentic-" + t + (".exe" if "windows" in t else "") for t in TARGETS]
    if version == "0.2.0":
        names.extend("fastgentic-engines-" + t + ".zip" for t in TARGETS
                     if t not in ("aarch64-apple-darwin", "x86_64-unknown-linux-gnu"))
    if any(not (directory / name).is_file() for name in names):
        raise ValueError("missing release asset; download the six artifacts from the qualified main build")
    with tempfile.TemporaryDirectory(dir=directory) as temp:
        stage = Path(temp)
        for name in names:
            asset, signature = directory / name, stage / (name + ".sig")
            subprocess.run(["minisign", "-S", "-s", "/dev/stdin", "-m", asset, "-x", signature],
                           input=key, check=True, timeout=60)
            subprocess.run(["minisign", "-V", "-p", public, "-m", asset, "-x", signature],
                           check=True, timeout=60)
        for signature in stage.iterdir():
            signature.replace(directory / signature.name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("version")
    parser.add_argument("--keychain", action="store_true")
    args = parser.parse_args()
    if args.keychain:
        raw = subprocess.check_output(["security", "find-generic-password", "-s",
                                      "org.fastgentic.release.minisign", "-a", "v1-ed25519", "-w"])
    else:
        raw = os.environ.pop("MINISIGN_SECRET_KEY", "").encode()
    try:
        sign(args.directory, args.version, key_bytes(raw), ROOT / "scripts/binstall/release.pub")
    except ValueError as exc:
        parser.exit(1, str(exc) + "\n")
