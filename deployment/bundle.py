"""Build and install a signed, offline OCI image layout without a registry."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

MANIFEST = "application/vnd.oci.image.manifest.v1+json"
CONFIG = "application/vnd.fastgentic.release.config.v1+json"
LAYER = "application/vnd.fastgentic.release.file.v1"
TITLE = "org.opencontainers.image.title"
MAX_FILE = 64 << 20
MAX_TOTAL = 256 << 20


def encoded(value):
    return json.dumps(value, separators=(",", ":"), sort_keys=True).encode()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def read(path, limit):
    if path.is_symlink() or not path.is_file() or path.stat().st_size > limit:
        raise ValueError(f"invalid or oversized file {path.name}")
    with path.open("rb") as stream:
        data = stream.read(limit + 1)
    if len(data) > limit:
        raise ValueError("file grew during read")
    return data


def name_of(name):
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,95}", name):
        raise ValueError("invalid package filename")
    return name


def signature(data, key, sig=None):
    public = subprocess.check_output(
        [
            "openssl",
            "pkey",
            *(["-pubin"] if sig is not None else []),
            "-in",
            key,
            "-pubout",
            "-outform",
            "DER",
        ],
        timeout=10,
    )
    if len(public) != 44 or public[:-32].hex() != "302a300506032b6570032100":
        raise ValueError("release root must be Ed25519")
    with tempfile.TemporaryDirectory() as tmp:
        msg = Path(tmp) / "manifest"
        msg.write_bytes(data)
        args = ["openssl", "pkeyutl", "-rawin", "-inkey", key, "-in", msg]
        if sig is None:
            return subprocess.check_output([*args, "-sign"], timeout=10).hex()
        raw = bytes.fromhex(sig)
        if len(raw) != 64:
            raise ValueError("invalid Ed25519 signature length")
        signed = Path(tmp) / "signature"
        signed.write_bytes(raw)
        subprocess.run(
            [*args, "-pubin", "-verify", "-sigfile", signed],
            check=True,
            timeout=10,
            stdout=subprocess.DEVNULL,
        )


def build(source, output, key):
    if output.exists():
        raise ValueError("output already exists")
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
        layout = Path(tmp) / "oci"
        blobs = layout / "blobs/sha256"
        blobs.mkdir(parents=True)

        def blob(data, kind):
            sha = digest(data)
            (blobs / sha).write_bytes(data)
            return dict(mediaType=kind, size=len(data), digest="sha256:" + sha)

        layers = []
        total = 0
        for path in sorted(source.iterdir()):
            name = name_of(path.name)
            data = read(path, MAX_FILE)
            total += len(data)
            if total > MAX_TOTAL or len(layers) >= 64:
                raise ValueError("package exceeds budget")
            layers.append({**blob(data, LAYER), "annotations": {TITLE: name}})
        obj = dict(
            schemaVersion=2,
            mediaType=MANIFEST,
            config=blob(b"{}", CONFIG),
            layers=layers,
        )
        obj["annotations"] = {"org.fastgentic.ed25519": signature(encoded(obj), key)}
        manifest = encoded(obj)
        desc = blob(manifest, MANIFEST)
        desc["annotations"] = {"org.opencontainers.image.ref.name": "release"}
        (layout / "index.json").write_bytes(
            encoded(dict(schemaVersion=2, manifests=[desc]))
        )
        (layout / "oci-layout").write_bytes(encoded({"imageLayoutVersion": "1.0.0"}))
        layout.rename(output)
    return digest(manifest)


def install(layout, releases, key):
    if json.loads(read(layout / "oci-layout", 256)) != {"imageLayoutVersion": "1.0.0"}:
        raise ValueError("unsupported OCI layout")
    index = json.loads(read(layout / "index.json", 8192))
    if index["schemaVersion"] != 2 or len(index["manifests"]) != 1:
        raise ValueError("expected one manifest")
    desc = index["manifests"][0]

    def content(d, kind, limit):
        match = re.fullmatch(r"sha256:([a-f0-9]{64})", d["digest"])
        if not match or d["mediaType"] != kind or not 0 <= d["size"] <= limit:
            raise ValueError("incompatible OCI descriptor")
        data = read(layout / "blobs/sha256" / match[1], d["size"])
        if digest(data) != match[1] or len(data) != d["size"]:
            raise ValueError("OCI blob digest or size mismatch")
        return data

    manifest = content(desc, MANIFEST, 65536)
    obj = json.loads(manifest)
    annotations = obj.pop("annotations")
    if set(annotations) != {"org.fastgentic.ed25519"}:
        raise ValueError("invalid signature envelope")
    signature(encoded(obj), key, annotations["org.fastgentic.ed25519"])
    if (
        obj["schemaVersion"] != 2
        or obj["mediaType"] != MANIFEST
        or content(obj["config"], CONFIG, 64) != b"{}"
        or len(obj["layers"]) > 64
    ):
        raise ValueError("unsupported release")
    releases.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    releases.mkdir(mode=0o700, exist_ok=True)
    release = releases / digest(manifest)
    with tempfile.TemporaryDirectory(dir=releases.parent) as tmp:
        folder = Path(tmp) / "verified"
        folder.mkdir()
        total = 0
        for layer in obj["layers"]:
            total += layer["size"]
            if total > MAX_TOTAL:
                raise ValueError("package exceeds budget")
            name = name_of(layer["annotations"][TITLE])
            with (folder / name).open("xb") as stream:
                stream.write(content(layer, LAYER, MAX_FILE))
        for required in (
            "deployment.json",
            "application.wasm",
            "infrastructure.wasm",
            "fastgentic-host",
        ):
            if not (folder / required).is_file():
                raise ValueError("missing " + required)
        os.chmod(folder / "fastgentic-host", 0o755)
        try:
            folder.rename(release)
        except OSError:
            if not release.is_dir() or release.is_symlink():
                raise
            expected = {p.name for p in folder.iterdir()}
            if expected != {p.name for p in release.iterdir()} or any(
                digest(read(folder / name, MAX_FILE))
                != digest(read(release / name, MAX_FILE))
                for name in expected
            ):
                raise ValueError("installed release differs from signed content")
            if not os.access(release / "fastgentic-host", os.X_OK):
                raise ValueError("installed host lacks execute permission")
    return release


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["build", "install"])
    parser.add_argument("source", type=Path)
    parser.add_argument("destination", type=Path)
    parser.add_argument("key", type=Path)
    args = parser.parse_args()
    print(
        (build if args.action == "build" else install)(
            args.source, args.destination, args.key
        )
    )
