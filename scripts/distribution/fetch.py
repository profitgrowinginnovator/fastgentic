"""Fetch the exact binary pinned by the published Cargo package."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from urllib.request import urlopen

spec = json.loads(sys.argv[2]).get(sys.argv[1])
if spec is None:
    sys.exit("No Fastgentic release for " + sys.argv[1])
base = Path(os.environ["LOCALAPPDATA"]) if os.name == "nt" else Path.home() / ".cache"
cache = base / "fastgentic-source"
cache.mkdir(mode=0o700, parents=True, exist_ok=True)
binary = cache / (spec["sha256"] + (".exe" if os.name == "nt" else ""))
if not binary.exists():
    with tempfile.TemporaryDirectory(dir=cache) as tmp:
        download = Path(tmp) / "asset"
        with urlopen(spec["url"], timeout=120) as src, download.open("xb") as dest:
            shutil.copyfileobj(src, dest)
        with download.open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != spec["sha256"]:
                sys.exit("Fastgentic release checksum mismatch.")
        download.chmod(0o700)
        try:
            download.rename(binary)
        except FileExistsError:
            pass
if os.name == "nt":
    sys.exit(subprocess.call([binary, *sys.argv[3:]]))
os.execv(binary, [str(binary), *sys.argv[3:]])
