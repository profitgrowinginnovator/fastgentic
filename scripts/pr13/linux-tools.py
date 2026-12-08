"""Fetch the two qualified Linux tool assets using their upstream SHA-256."""
from pathlib import Path
import hashlib
import io
import sys
import tarfile
import urllib.request

dest = Path(sys.argv[1])
dest.mkdir(parents=True, exist_ok=True)
for name, url, checksum in (
    (
        "wac",
        "https://github.com/bytecodealliance/wac/releases/download/v0.12.0/wac-cli-x86_64-unknown-linux-musl",
        "7cd490edbd452221ef89e6750fc43eacc9b71b1242095eb577cb9a3bf0d3beda",
    ),
    (
        "wasm-tools",
        "https://github.com/bytecodealliance/wasm-tools/releases/download/v1.264.0/wasm-tools-1.264.0-x86_64-linux.tar.gz",
        "cd8f0476b2cf39b5ea938b1617cfd26b288323049ba623db111b49da718fd4a1",
    ),
):
    with urllib.request.urlopen(url, timeout=120) as response:
        b = response.read(64 << 20)
    if hashlib.sha256(b).hexdigest() != checksum:
        raise ValueError("asset digest differs")
    if name == "wasm-tools":
        with tarfile.open(fileobj=io.BytesIO(b), mode="r:gz") as archive:
            b = archive.extractfile("wasm-tools-1.264.0-x86_64-linux/wasm-tools").read()
    (dest / name).write_bytes(b)
    (dest / name).chmod(0o755)
    print(name, checksum)
