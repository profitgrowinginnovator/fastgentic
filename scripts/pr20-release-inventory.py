"""Generate local qualification inventories from locked inputs; never infer release provenance."""
import argparse
import base64
import hashlib
import json
from pathlib import Path
import tomllib
from urllib.parse import quote

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--output", type=Path, required=True)
parser.add_argument("--native-notices", type=Path, required=True)
parser.add_argument("--runtime", type=Path, default=root / "target/pr-20/source-install")
args = parser.parse_args()
args.runtime = args.runtime.resolve()
out = args.output.resolve()
out.mkdir(parents=True, exist_ok=True)

def load(path):
    return json.loads(path.read_text())

def save(name, value):
    (out / name).write_text(json.dumps(value, indent=2) + "\n")

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

components = []
for package in tomllib.loads((root / "Cargo.lock").read_text())["package"]:
    if "source" not in package:
        continue
    item = {"type": "library", "name": package["name"], "version": package["version"],
            "purl": "pkg:cargo/" + package["name"] + "@" + package["version"]}
    if package.get("checksum"):
        item["hashes"] = [{"alg": "SHA-256", "content": package["checksum"]}]
    components.append(item)

npm_licenses = []
locks = ["sdk", "examples/federation", "examples/travel/mcp"]
for folder in locks:
    lock = load(root / folder / "package-lock.json")
    for path, package in lock.get("packages", {}).items():
        if not path:
            continue
        installed = root / folder / path
        metadata = load(installed / "package.json") if (installed / "package.json").exists() else {}
        license_name = package.get("license") or metadata.get("license")
        evidence = folder + "/package-lock.json"
        if not license_name:
            notice = installed / "LICENSE"
            if notice.exists() and notice.read_text().startswith("MIT License"):
                license_name = "MIT"
                evidence = str(notice.relative_to(root))
        if not license_name:
            raise ValueError("Missing licence evidence: " + folder + "/" + path)
        npm_licenses.append({"lockfile": folder + "/package-lock.json", "package": path,
                             "version": package.get("version") or metadata.get("version"),
                             "license": license_name, "license_evidence": evidence,
                             "integrity": package.get("integrity", "Workspace source")})
        if package.get("link") or not package.get("version"):
            continue
        name = metadata.get("name") or path.rsplit("node_modules/", 1)[-1]
        item = {"type": "library", "name": name, "version": package["version"],
                "bom-ref": "npm:" + folder + ":" + path,
                "purl": "pkg:npm/" + quote(name, safe="/") + "@" + package["version"],
                "licenses": [{"license": {"name": license_name}}],
                "properties": [{"name": "lockfile", "value": folder + "/package-lock.json"}]}
        integrity = package.get("integrity", "")
        if integrity.startswith("sha512-"):
            item["hashes"] = [{"alg": "SHA-512", "content": base64.b64decode(integrity[7:]).hex()}]
        components.append(item)

native_licenses = load(args.native_notices.resolve() / "packages.json")
if any(not package.get("license") for package in native_licenses):
    raise ValueError("Missing native registry licence metadata")
save("native-license-inventory.json", native_licenses)
save("npm-license-inventory.json", npm_licenses)
save("sbom.cdx.json", {"bomFormat": "CycloneDX", "specVersion": "1.5", "version": 1,
                      "metadata": {"component": {"type": "application", "name": "Fastgentic PR-20 source qualification", "version": "0.1.0-local"}},
                      "components": components})
subjects = [root / "Cargo.lock", *(root / folder / "package-lock.json" for folder in locks),
            (args.runtime / "runtime.json" if (args.runtime / "runtime.json").exists() else root / "target/pr-20/source-runtime.json"), args.runtime / "bin/fastgentic",
            *(args.runtime / "libexec/fastgentic" / name for name in ["fastgentic-host", "fastgentic-compiler"]),
            *(root / "examples/house-buying" / name for name in ["flagship.json", "scenarios.json"])]
save("source-provenance.json", {"kind": "local-source-qualification", "signed_attestation": False,
                               "platform": "aarch64-apple-darwin", "files": {str(path.relative_to(root)): digest(path) for path in subjects},
                               "notes": "Unborn local repository; no commit or published-build provenance claimed. Registry checksums and npm tarball integrity come from the locks."})
model_layers = []
cache = root / "target/pr-07/embedding-models"
for model, tag in [("gemma3", "latest"), ("all-minilm", "22m")]:
    manifest = cache / "manifests/registry.ollama.ai/library" / model / tag
    if not manifest.exists():
        raise ValueError("Missing qualified model manifest: " + model)
    layers = load(manifest)
    terms = []
    for layer in layers["layers"]:
        blob = cache / "blobs" / layer["digest"].replace(":", "-")
        if "license" in layer["mediaType"]:
            if digest(blob) != layer["digest"].split(":", 1)[1]:
                raise ValueError("Model licence layer digest mismatch")
            terms.append({"sha256": digest(blob), "file": str(blob.relative_to(root)), "media_type": layer["mediaType"]})
    model_layers.append({"model": model, "tag": tag, "manifest_sha256": digest(manifest), "upstream_licence_layers": terms,
                         "redistributed_weights": False, "legal_approval_claimed": False})
save("model-license-layer-inventory.json", model_layers)
print(json.dumps({"result": "passed", "sbom_entries": len(components), "native_licences": len(native_licenses),
                  "npm_licences": len(npm_licenses), "model_manifests": len(model_layers)}))
