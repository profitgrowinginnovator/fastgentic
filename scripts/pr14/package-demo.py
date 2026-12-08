"""Assemble the macOS arm64 offline SDK demo from qualified release inputs."""
import argparse
import hashlib
import json
from pathlib import Path
import tarfile
import tempfile

root = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser()
parser.add_argument("archive", type=Path)
args = parser.parse_args()
assets = [
    "scripts/pr14/demo.py",
    "scripts/pr12/fixture.py",
    "scripts/pr12/profile_assets.py",
    "scripts/package-infrastructure.py",
    "cli/ingress.py",
    "examples/network/read_node.sql",
    "examples/infrastructure/resource-policy.json",
    "examples/embedded-react/index.html",
    "docs/evidence/pr-11/runtime.json",
    "target/pr-11/runtime/fastgentic-host",
    "target/pr-12/application/application.wasm",
    "target/pr-12/application/definition.json",
    "target/pr-12/dispatch/application.wasm",
    "target/pr-12/dispatch/definition.json",
    "target/pr-14/onboarding/application.wasm",
    "target/pr-14/embedded-infrastructure.wasm",
    "target/pr-14/app.js",
]
packages = [
    "fastgentic-" + name + "-0.1.0.tgz" for name in ("client", "react", "react-native")
]
packages.append("react-native-community-template-0.88.2.tgz")
files = {path: "runtime/" + path for path in assets}
files.update({"target/pr-14/packages/" + name: "packages/" + name for name in packages})
files.update(
    {
        "docs/sdk/release-quickstart.md": "README.md",
        "target/pr-14/headless.mjs": "headless.mjs",
        "scripts/pr14/start-demo.py": "start.py",
        "LICENSE": "LICENSE",
    }
)
pins = json.loads((root / "docs/evidence/pr-11/runtime.json").read_bytes())["binaries"]
host = root / "target/pr-11/runtime/fastgentic-host"
with host.open("rb") as f:
    if hashlib.file_digest(f, "sha256").hexdigest() != pins[host.name]:
        raise ValueError("demo host differs from the qualified release")
args.archive.parent.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory(dir=args.archive.parent) as temp:
    staged = Path(temp) / "sdk.tar.gz"
    with tarfile.open(staged, "w:gz") as out:
        for source, dest in sorted(files.items()):
            path = root / source
            if path.is_symlink() or not path.is_file():
                raise ValueError(f"Missing regular release input: {source}")
            out.add(path, arcname="fastgentic-sdk/" + dest, recursive=False)
    staged.replace(args.archive)
with args.archive.open("rb") as f:
    print(hashlib.file_digest(f, "sha256").hexdigest(), args.archive.name)
