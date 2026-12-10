"""Prepare a new local CLI project from the checked-out example fixtures."""
import argparse
import json
from pathlib import Path
import secrets
import runpy
import shutil
import subprocess
import sys
import time

root = Path(__file__).resolve().parents[2]
target = root / "target"
cli = shutil.which("fastgentic")


def write(path, data):
    path.write_text(json.dumps(data, indent=2) + "\n")


def read(path):
    return json.loads(path.read_bytes())


def command(*args, cwd):
    subprocess.run([cli, *args], check=True, cwd=cwd, timeout=300)


def prepare(kind, project):
    application, route, sample = {
        "infrastructure": ("local", "artifacts", {"op": "put", "data_hex": "cafe"}),
        "onboarding": (
            "onboarding",
            "start",
            {"reference": "synthetic-42", "consent": True},
        ),
        "toy": ("toy", "main", {"text": "Ada"}),
        "invoice": ("invoice", "validate", {"approved": True}),
        "invoice-mcp": ("invoice", "validate", {"approved": True}),
        "invoice-ai": (
            "invoice",
            "assess",
            {
                "amount": 6400,
                "duplicate": False,
                "note": "Supplier requests a bank account change that has not been independently verified.",
            },
        ),
        "dispatch": ("dispatch", "lookup", {"node": "edge-a"}),
        "mcp-server": ("invoice", "mcp", {"listen": "127.0.0.1:49408"}),
        "network": ("network", "topology", {"node": "edge-a"}),
        "conveyancing": ("conveyancing", "review", {}),
    }[kind]
    command("init", project, cwd=root)
    config = read(project / "fastgentic.json")
    alias = application + "." + route
    config.update(public={alias: route}, scopes=["invoke:" + route])
    work = project / ".fastgentic" / "fixture"
    work.mkdir()
    deployment = None
    if kind in ("toy", "invoice", "invoice-mcp", "onboarding"):
        source = root / "examples" / application
        if kind == "toy":
            config["registry"] = str(target / "pr-03/extension/registry")
        if kind == "invoice-mcp":
            config["registry"] = str(target / "pr-07/registry")
        for item in source.glob("*.json"):
            shutil.copyfile(item, project / item.name)
        write(project / "fastgentic.json", config)
        entry = "application-mcp.json" if kind == "invoice-mcp" else "application.json"
        command("build", entry, "-o", "application.wasm", cwd=project)
    elif kind == "infrastructure":
        package = runpy.run_path(str(root / "scripts/package-infrastructure.py"))[
            "package"
        ]
        destination = work / "profile"
        package(
            target / "pr-05/local.wasm",
            target / "pr-05/local.lock.json",
            root / "examples/infrastructure/artifact-binding.json",
            project / ".fastgentic/development.pem",
            "development",
            "local",
            2000000000000,
            destination,
        )
        (destination / "data").mkdir()
        deployment = destination / "deployment.json"
        identity = "local-user"
    elif kind == "mcp-server":
        token = secrets.token_urlsafe(40)
        runpy.run_path(str(root / "scripts/verify-pr08.py"))["package"](
            work, 49408, token
        )
        (project / ".fastgentic/mcp-token").write_text(token)
        deployment = work / "deploy.json"
        identity = "operator"
    elif kind in ("network", "dispatch"):
        sys.path.insert(0, str(root / "scripts/pr12"))
        from fixture import Site

        site = Site(work)
        routes = (
            ["topology", "sql"] if kind == "network" else ["lookup", "topology", "sql"]
        )
        deployment = site.config(kind, routes, durable=True)
        identity = "noc"
    elif kind == "conveyancing":
        sys.path.insert(0, str(root / "scripts/pr09"))
        import durable_review

        durable_review.host = target / "pr-11/runtime/fastgentic-host"
        deployment, versions = durable_review.exercise(
            work, on_deployment=lambda _work, dep, versions: (dep, versions)
        )
        sample = {
            "case_id": "case",
            "original": versions["original"],
            "deadline": int(time.time() * 1000) + 86400000,
        }
        identity = "engine"
    else:
        ai = runpy.run_path(str(root / "scripts/verify-invoice-ai.py"))
        key = subprocess.check_output(
            [
                "openssl",
                "pkey",
                "-in",
                project / ".fastgentic/development.pem",
                "-outform",
                "DER",
            ],
            timeout=10,
        )
        ai["deployment"](work, signing_key_der=key)
        deployment = work / "deployment.json"
        for name in ("policy-index", "execution-store"):
            (work / name).mkdir()
        identity = "user"
        seed_index(work, deployment, project, config)
    if deployment:
        binding = read(deployment)
        artifact = (deployment.parent / binding["routes"][route]["component"]).resolve()
        # Relative file mounts and releases are resolved from the deployment directory.
        write(project / "fastgentic.json", config)
        (project / "application.wasm").symlink_to(artifact)
        (project / "deployment.json").symlink_to(deployment)
        print(
            f"fastgentic run application.wasm --deployment deployment.json --identity {identity}"
        )
    else:
        print("fastgentic run application.wasm --profile local")
    write(project / "input.json", sample)
    print(f"fastgentic invoke {alias} --input input.json")


def seed_index(work, deployment, project, config):
    sys.path.insert(0, str(root / "scripts/pr13"))
    from acceptance import service

    cfg = read(deployment)
    route = cfg["routes"]["policy-index"]
    scopes = json.loads(read(work / route["release"])["manifest"])["max_grants"]
    seed = {
        "routes": {"policy-index": route},
        "trust_roots": cfg["trust_roots"],
        "identities": {
            "indexer": {
                "actor": "indexer",
                "tenant": "acme",
                "scopes": ["invoke:policy-index", *scopes],
            }
        },
        "execution_limits": cfg["execution_limits"],
    }
    path = work / "index.json"
    write(path, seed)
    write(project / "fastgentic.json", {**config, "public": {"seed": "policy-index"}})
    with service(
        cli, project, route["component"], "--deployment", path, "--identity", "indexer"
    ):
        for key, text in read(
            root / "examples/invoice/knowledge/policy-cards.json"
        ).items():
            write(
                work / "seed.json",
                {
                    "op": "upsert",
                    "id": key,
                    "expected": 0,
                    "access": "finance",
                    "text": text,
                },
            )
            command("invoke", "seed", "--input", work / "seed.json", cwd=project)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "example",
        choices=[
            "dispatch",
            "mcp-server",
            "infrastructure",
            "onboarding",
            "toy",
            "invoice",
            "invoice-ai",
            "invoice-mcp",
            "conveyancing",
            "network",
        ],
    )
    parser.add_argument("directory", type=Path, help="new project directory")
    args = parser.parse_args()
    if not cli:
        parser.error("put the extracted Fastgentic release bin directory on PATH")
    try:
        prepare(args.example, args.directory.resolve())
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(1, f"Example preparation failed: {error}\n")
