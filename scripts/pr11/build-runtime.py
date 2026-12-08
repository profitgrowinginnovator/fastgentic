"""Build both PR-11 native binaries from the repository toolchain and lockfile."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

root = Path(__file__).resolve().parents[2]
lock = root / "Cargo.lock"
out = root / "target/pr-11/runtime"
out.mkdir(parents=True, exist_ok=True)
names = ["fastgentic-host", "fastgentic-compiler"]
subprocess.run(
    [
        "cargo",
        "build",
        "--release",
        "--locked",
        "--offline",
        "-p",
        names[0],
        "-p",
        names[1],
    ],
    cwd=root,
    check=True,
    timeout=1800,
)
digests = {}
for name in names:
    binary = out / name
    # Replace the directory entry without writing into a running executable's inode.
    with tempfile.TemporaryDirectory(dir=out) as temp:
        staged = Path(temp) / name
        shutil.copy2(root / "target/release" / name, staged)
        staged.replace(binary)
    digests[name] = hashlib.sha256(binary.read_bytes()).hexdigest()
(version,) = [
    p["version"]
    for p in tomllib.loads(lock.read_text())["package"]
    if p["name"] == "wasmtime"
]
manifest = dict(
    wasmtime=version,
    lock_sha256=hashlib.sha256(lock.read_bytes()).hexdigest(),
    rustc=subprocess.check_output(["rustc", "-V"], text=True).strip(),
    binaries=digests,
)
(out / "runtime.json").write_text(json.dumps(manifest, indent=2) + "\n")
print(json.dumps(manifest, indent=2))
