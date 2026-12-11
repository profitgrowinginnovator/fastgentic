"""Sign only public demo packages and append immutable objects to the publication branch."""
import argparse
import json
import re
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "scripts/distribution"))
from sign import key_bytes

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("packages", type=Path)
args = parser.parse_args()
packages = args.packages.resolve()
raw = os.environ.pop("MINISIGN_SECRET_KEY", "").encode()

def run(*command, cwd=root, **kwargs):
    return subprocess.run(command, cwd=cwd, check=True, timeout=600, **kwargs)

with tempfile.TemporaryDirectory(prefix="fastgentic-demo-publication-") as temporary:
    stage = Path(temporary)
    key = stage / "release.key"
    key.write_bytes(key_bytes(raw))
    key.chmod(0o600)
    sequence = str(int(time.time()))
    publications = []
    catalog = json.loads((root / "scripts/demos/catalog.json").read_text())
    if catalog["schema_version"] != 1:
        raise ValueError("Unsupported publisher catalog")
    for entry in catalog["demos"]:
        demo, manifest = entry["id"], entry["manifest"]
        if not re.fullmatch(r"[a-z][a-z0-9-]{0,63}", demo):
            raise ValueError("Invalid demo identity")
        output = stage / demo
        run("node", "scripts/demos/publication.mjs", manifest,
            str(packages / demo), str(output), str(key), sequence)
        publications.append(output)
    key.unlink()
    checkout = stage / "branch"
    checkout.mkdir()
    format = subprocess.check_output(["git", "rev-parse", "--show-object-format"], cwd=root, text=True).strip()
    origin = subprocess.check_output(["git", "remote", "get-url", "origin"], cwd=root, text=True).strip()
    run("git", "init", f"--object-format={format}", cwd=checkout)
    run("git", "remote", "add", "origin", origin, cwd=checkout)
    auth = ["git", "-c", "credential.helper=", "-c", "credential.helper=!gh auth git-credential"]
    existing = subprocess.check_output([*auth, "ls-remote", "--heads", "origin", "demo-publications"], cwd=checkout, text=True).strip()
    if existing:
        run(*auth, "fetch", "--depth=1", "origin", "demo-publications", cwd=checkout)
        run("git", "switch", "-c", "demo-publications", "FETCH_HEAD", cwd=checkout)
    else:
        run("git", "switch", "--orphan", "demo-publications", cwd=checkout)
    for publication in publications:
        shutil.copytree(publication, checkout, dirs_exist_ok=True)
    run("git", "add", "objects", *[p.name for p in checkout.iterdir() if len(p.name) in (40, 64)], cwd=checkout)
    run("git", "-c", "user.name=Fastgentic release", "-c", "user.email=release@fastgentic.invalid",
        "commit", "-m", f"Publish authenticated demo snapshots {sequence}", cwd=checkout)
    # Ordinary fast-forward push: a competing publication fails safely and is retried.
    run(*auth, "push", "origin", "HEAD:refs/heads/demo-publications", cwd=checkout)
