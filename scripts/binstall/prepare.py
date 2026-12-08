"""Package qualified release archives for cargo-binstall and generate the crates.io manifest."""
import argparse
import base64
import hashlib
import json
import re
from pathlib import Path
import shutil
import tarfile
import tempfile
import tomllib
import zipapp

root = Path(__file__).resolve().parents[2]
here = Path(__file__).resolve().parent
repo = "https://github.com/profitgrowinginnovator/fastgentic"
platforms = {"macos-arm64": "aarch64-apple-darwin", "linux-amd64": "x86_64-unknown-linux-gnu"}
version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
parser = argparse.ArgumentParser(description=__doc__)
for platform in platforms:
    parser.add_argument("--" + platform, required=True, type=Path)
parser.add_argument("--public-key", required=True, type=Path, help="Minisign release public key")
parser.add_argument("--out", required=True, type=Path)
args = parser.parse_args()
key = args.public_key.read_text().splitlines()[-1]
decoded = base64.b64decode(key, validate=True)
if len(decoded) != 42 or decoded[:2] != b"Ed":
    parser.error("expected a Minisign Ed25519 public key")
release_pins = None
public_key = here / "release.pub"
if public_key.is_file() and key == public_key.read_text().splitlines()[-1]:
    release_pins = json.loads((here / f"v{version}.json").read_bytes())
    if release_pins["cargo_lock"] != hashlib.sha256((root / "Cargo.lock").read_bytes()).hexdigest():
        parser.error("production release pins refer to a different Cargo.lock")
args.out.parent.mkdir(parents=True, exist_ok=True)
if args.out.exists():
    parser.error("--out must be a new directory")
with tempfile.TemporaryDirectory(dir=args.out.parent) as temp:
    stage = Path(temp)
    product = stage / "output"
    crate = product / "crate"
    (crate / "src").mkdir(parents=True)
    targets = {}
    for platform, triple in platforms.items():
        archive = getattr(args, platform.replace("-", "_"))
        with tarfile.open(archive, "r:gz") as tar:
            manifests = [m for m in tar if len(Path(m.name).parts) == 2 and Path(m.name).name == "inventory.json"]
            if len(manifests) != 1:
                raise ValueError(f"{archive}: expected a single release inventory")
            entry = manifests[0]
            if not entry.isfile() or Path(entry.name).parts[0] != f"fastgentic-{platform}":
                raise ValueError("invalid release inventory path")
            inventory = json.load(tar.extractfile(entry))
            if inventory["cargo_lock"] != hashlib.sha256((root / "Cargo.lock").read_bytes()).hexdigest():
                raise ValueError(f"{archive}: Cargo.lock differs from release checkout")
            files = {}
            for member in tar.getmembers():
                parts = Path(member.name).parts
                if not parts or parts[0] != Path(entry.name).parts[0] or ".." in parts:
                    raise ValueError(f"{archive}: unexpected member path")
                if member.isdir() or member is entry:
                    continue
                name = "/".join(parts[1:])
                if not member.isfile() or name in files:
                    raise ValueError(f"{archive}: invalid inventory member {name}")
                with tar.extractfile(member) as stream:
                    files[name] = hashlib.file_digest(stream, "sha256").hexdigest()
            if files != inventory["files"] or "bin/fastgentic" not in files:
                raise ValueError(f"{archive}: release inventory verification failed")
            if inventory["platform"] != platform or inventory["version"] != version:
                raise ValueError(f"{archive}: release platform/version mismatch")
        if release_pins is not None:
            hashes = release_pins["platforms"][platform]
            for program in ("fastgentic", "fastgentic-host", "fastgentic-compiler"):
                folder = "bin" if program == "fastgentic" else "libexec/fastgentic"
                if files[f"{folder}/{program}"] != hashes[program]:
                    raise ValueError(f"{archive}: {program} differs from release pins")
        asset = f"fastgentic-{triple}"
        with archive.open("rb") as f:
            spec = {"sha256": hashlib.file_digest(f, "sha256").hexdigest(),
                    "size": archive.stat().st_size,
                    "root": Path(entry.name).parts[0],
                    "url": f"{repo}/releases/download/v{version}/{asset}"}
        targets[triple] = spec
        source = stage / triple
        source.mkdir()
        shutil.copyfile(here / "launcher.py", source / "launcher.py")
        (source / "__main__.py").write_text(
            "import sys\nfrom launcher import main\n"
            f"main({spec!r}, sys.argv[1:], sys.argv[0])\n"
        )
        shutil.copyfile(archive, source / "payload.tgz")
        zipapp.create_archive(source, product / asset, interpreter="/usr/bin/env -S python3 -I")
    (crate / "Cargo.toml").write_text(f'''[package]
name = "fastgentic"
version = "{version}"
edition = "2024"
license = "MIT"
description = "Install and run the Fastgentic signed WASI application runtime"
repository = "{repo}"
include = ["src/**", "LICENSE", "README.md"]

[package.metadata.binstall]
pkg-url = "{{ repo }}/releases/download/v{{ version }}/{{ name }}-{{ target }}"
pkg-fmt = "bin"
disabled-strategies = ["quick-install", "compile"]

[package.metadata.binstall.signing]
algorithm = "minisign"
pubkey = "{key}"
file = "{{ url }}.sig"

[workspace]
''')
    for name in ["main.rs", "launcher.py"]:
        shutil.copyfile(here / name, crate / "src" / name)
    (crate / "src/targets.json").write_text(json.dumps(targets, indent=2) + "\n")
    shutil.copyfile(root / "LICENSE", crate / "LICENSE")
    readme = (root / "README.md").read_text()
    readme = re.sub(r"\]\((?![a-z]+://|#)([^)\s]+)\)",
                    lambda match: f"]({repo}/blob/v{version}/{match[1]})", readme)
    (crate / "README.md").write_text(readme)
    product.rename(args.out)
