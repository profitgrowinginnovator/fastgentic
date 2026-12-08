"""Build an offline SDK archive. Only declarative profiles, assets and frontend code are shipped."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "scripts/pr12"))
from fixture import Site

parser = argparse.ArgumentParser()
parser.add_argument("archive", type=Path)
args = parser.parse_args()
args.archive.parent.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory(dir=args.archive.parent) as scratch:
    stage = Path(scratch).resolve()
    work = stage / "fixture"
    work.mkdir()
    site = Site(work, [15555], root / "target/pr-14/embedded-infrastructure.wasm")
    site.deploy["routes"].update(site.sign("onboarding", root / "target/pr-14/onboarding/application.wasm",
        {"start": {"capability": "start", "contract": "onboarding.start@1", "max_grants": []}}, False)["routes"])
    bundle = stage / "fastgentic-sdk"
    assets = bundle / "components"
    assets.mkdir(parents=True)
    profiles = {}
    scopes = {"http:token-sha256:" + hashlib.sha256(site.token.encode()).hexdigest(): "$session-token",
              "tcp:listen:127.0.0.1:15555": "$guest-listener"}
    for name, routes, durable in [
        ("workspace", ["lookup", "topology", "sql", "start"], True),
        ("adapter", ["ag-ui", "topology", "sql"], True),
        ("observation", ["history"], False),
    ]:
        cfg = json.loads(site.config(name, routes, durable).read_bytes())
        del cfg["trust_roots"]
        for actor in cfg["identities"].values():
            actor["scopes"] = [scopes.get(s, s) for s in actor["scopes"]]
        for route in cfg["routes"].values():
            source = Path(route["component"])
            manifest = json.loads(json.loads(Path(route.pop("release")).read_bytes())["manifest"])
            digest = hashlib.sha256(source.read_bytes()).hexdigest()
            if manifest["sha256"] != digest:
                raise ValueError("signed component differs from source")
            dest = assets / (digest + ".wasm")
            if not dest.exists():
                shutil.copyfile(source, dest)
            route["component"] = "components/" + dest.name
            manifest["max_grants"] = [scopes.get(s, s) for s in manifest["max_grants"]]
            route["manifest"] = manifest
            for mount in route.get("files", []):
                mount["path"] = Path(mount["path"]).relative_to(work).as_posix()
        profiles[name] = cfg
    profile = {"profiles": profiles, "actor": "noc", "adapter_identity": "api",
        "adapter_route": "ag-ui", "adapter_contract": "adapter.ag-ui@1",
        "history_route": "history", "history_contract": "local.execution-history@1",
        "public": {"onboarding.start": ["start","onboarding.start@1"],
                   "dispatch.lookup": ["lookup","dispatch.lookup@1"],
                   "network.topology": ["topology","network.topology@1"]},
        "components": ["NetworkTopology@2", "NetworkTopology@1"]}
    (bundle / "profile.json").write_text(json.dumps(profile, sort_keys=True))
    for folder in ("sql", "statements"):
        shutil.copytree(work / folder, bundle / "seed" / folder)
    (bundle / "packages").mkdir()
    for name in ("client", "react", "react-native"):
        filename = "fastgentic-" + name + "-0.1.0.tgz"
        shutil.copyfile(root / "target/pr-14/packages" / filename, bundle / "packages" / filename)
    template = "react-native-community-template-0.88.2.tgz"
    shutil.copyfile(root / "target/pr-14/packages" / template, bundle / "packages" / template)
    for source, dest in [("docs/sdk/release-quickstart.md","README.md"),("LICENSE","LICENSE"),
                         ("target/pr-14/app.js","app.js"),("target/pr-14/headless.mjs","headless.mjs"),
                         ("examples/embedded-react/index.html","index.html")]:
        shutil.copyfile(root / source, bundle / dest)
    staged = stage / "release.tar.gz"
    with tarfile.open(staged, "w:gz") as out:
        out.add(bundle, arcname="fastgentic-sdk")
    subprocess.run([sys.executable, root / "scripts/distribution/inspect_payload.py", "archive", staged],check=True)
    staged.replace(args.archive)
