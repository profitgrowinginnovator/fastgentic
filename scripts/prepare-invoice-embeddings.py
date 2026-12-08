"""Fetch only the pinned development embedding model into the ignored build directory."""
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
cache = root / "target/pr-07/embedding-models"
manifest = cache / "manifests/registry.ollama.ai/library/all-minilm/22m"
manifest_digest = "1b226e2802dbb772b5fc32a58f103ca1804ef7501331012de126ab22f67475ef"
registry = "https://registry.ollama.ai/v2/library/all-minilm"


def verified(path, expected):
    if not path.is_file():
        return False
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest() == expected


def fetch(url, path, digest):
    if verified(path, digest):
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=path.parent) as work:
        staged = Path(work) / "download"
        subprocess.run(["curl", "-fsSL", "--proto", "=https", "--proto-redir", "=https",
                        "--max-time", "180", "--retry", "2", url, "-o", staged], check=True)
        if not verified(staged, digest):
            raise ValueError(f"unexpected SHA-256 for {path.name}")
        staged.replace(path)


fetch(registry + "/manifests/22m", manifest, manifest_digest)
descriptor = json.loads(manifest.read_bytes())
for entry in [descriptor["config"], *descriptor["layers"]]:
    algorithm, digest = entry["digest"].split(":")
    assert algorithm == "sha256" and len(digest) == 64
    fetch(registry + "/blobs/" + entry["digest"], cache / "blobs" / ("sha256-" + digest), digest)
print(manifest_digest, cache)
