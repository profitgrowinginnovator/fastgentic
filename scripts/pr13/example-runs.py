"""Exercise the instructions in examples/README.md with disposable example projects."""
import argparse
import contextlib
import json
import os
from pathlib import Path
import runpy
import socket
import subprocess
import tempfile
import time
from urllib.request import urlopen
from acceptance import run, service

root = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument(
    "examples",
    nargs="+",
    choices=[
        "mcp-server",
        "dispatch",
        "infrastructure",
        "onboarding",
        "toy",
        "invoice",
        "invoice-mcp",
        "network",
        "invoice-ai",
        "conveyancing",
    ],
)
args = parser.parse_args()
cli = args.cli.resolve()
os.environ["PATH"] = str(cli.parent) + os.pathsep + os.environ["PATH"]
for kind in args.examples:
    with tempfile.TemporaryDirectory(
        prefix="fg-example-", dir="/tmp"
    ) as temp, contextlib.ExitStack() as stack:
        work = Path(temp)
        project = work / "project"
        if kind in ("invoice-ai", "conveyancing"):
            port = 49271 if kind == "invoice-ai" else 49273
            with socket.socket() as probe:
                probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                probe.bind(("127.0.0.1", port))
            log = stack.enter_context((work / "ollama.log").open("w"))
            models = work / "models"
            isolate = runpy.run_path(str(root / "scripts/probe-invoice-model.py"))[
                "isolate_cache"
            ]
            manifests = Path("manifests/registry.ollama.ai/library")
            isolate(
                models,
                manifests / "gemma3/latest",
                "a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a",
            )
            if kind == "invoice-ai":
                isolate(
                    models,
                    manifests / "all-minilm/22m",
                    "1b226e2802dbb772b5fc32a58f103ca1804ef7501331012de126ab22f67475ef",
                    root / "target/pr-07/embedding-models",
                )
            proc = subprocess.Popen(
                ["ollama", "serve"],
                env={
                    **os.environ,
                    "OLLAMA_HOST": f"127.0.0.1:{port}",
                    "OLLAMA_NO_CLOUD": "1",
                    "OLLAMA_MODELS": str(models),
                    "OLLAMA_NOPRUNE": "1",
                },
                stdout=log,
                stderr=log,
            )

            def stop():
                proc.terminate()
                try:
                    proc.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait(timeout=5)

            stack.callback(stop)
            for _ in range(100):
                try:
                    with urlopen(f"http://127.0.0.1:{port}/api/version", timeout=1):
                        break
                except OSError:
                    time.sleep(0.2)
            else:
                raise RuntimeError(
                    "model startup failed: " + (work / "ollama.log").read_text()[-1500:]
                )
        artifact = "application.wasm"
        if kind == "mcp-server":
            subprocess.run(["node", root / "examples/invoice/serve-mcp.mjs", project], check=True, timeout=240)
            artifact = ".fastgentic/mcp/mcp/infrastructure.wasm"
        elif kind in ("invoice", "onboarding"):
            run(cli, "init", project, "--example", kind, cwd=work)
            run(cli, "build", "application.json", "-o", artifact, cwd=project)
        else:
            subprocess.run(["python3", root / "scripts/reference-examples/prepare.py", kind, project], check=True, timeout=600)
        identity = {
            "mcp-server": "operator",
            "dispatch": "noc",
            "infrastructure": "local-user",
            "invoice-ai": "user",
            "network": "noc",
            "conveyancing": "engine",
        }.get(kind)
        options = (
            ["--deployment", "deployment.json", "--identity", identity]
            if identity
            else ["--profile", "local"]
        )
        alias = next(
            iter(json.loads((project / "fastgentic.json").read_bytes())["public"])
        )
        if kind in ("invoice-ai", "network"):
            cap = alias.split(".")[-1]
            case = {
                "capability": cap,
                "input": json.loads((project / "input.json").read_text()),
                "expected_fields": {"recommendation": "review"}
                if kind == "invoice-ai"
                else {"engineer": "field-tech"},
            }
            (project / "cases.json").write_text(json.dumps({"reference": case}))
            checks = json.loads(
                run(
                    cli,
                    "test",
                    "application.wasm",
                    "--deployment",
                    "deployment.json",
                    "--identity",
                    identity,
                    "--cases",
                    "cases.json",
                    cwd=project,
                )
            )
            assert checks == {"passed": ["reference"]}
        with service(cli, project, artifact, *options):
            if kind == "mcp-server":
                with subprocess.Popen(
                    [cli, "invoke", alias, "--input", "input.json"], cwd=project
                ) as proc:
                    try:
                        subprocess.run(
                            [
                                "node",
                                root / "examples/invoice/mcp-client.mjs",
                            ],
                            cwd=project,
                            timeout=100,
                            check=True,
                        )
                        assert proc.wait(timeout=60) == 0
                    finally:
                        if proc.poll() is None:
                            proc.kill()
                continue
            result = json.loads(
                run(cli, "invoke", alias, "--input", "input.json", cwd=project)
            )
            if kind == "dispatch":
                assert result["status"] == "waiting" and result[
                    "subscription"
                ].startswith("child:")
                child = result["subscription"][6:]
                assert (
                    json.loads(run(cli, "resume", child, cwd=project))["status"]
                    == "completed"
                )
                result = json.loads(
                    run(cli, "resume", result["execution"], cwd=project)
                )
            if kind == "infrastructure":
                import hashlib

                assert hashlib.sha256(bytes.fromhex("cafe")).hexdigest() in json.dumps(
                    result
                ), result
                print("infrastructure", result, flush=True)
                continue
            for _ in range(8):
                if result["status"] != "runnable":
                    break
                result = json.loads(
                    run(cli, "resume", result["execution"], cwd=project)
                )
        print(kind, result, flush=True)
        if kind == "conveyancing":
            assert (
                result["status"] == "waiting"
                and result["subscription"] == "review-case"
            )
        else:
            assert result["status"] == "completed"
            output = json.loads(result["output_json"])
            if kind == "invoice-ai":
                assert output["recommendation"] == "review" and output["citations"]
            elif kind in ("network", "dispatch"):
                assert output["engineer"] == "field-tech"
            elif kind == "onboarding":
                assert output == {
                    "reference": "synthetic-42",
                    "stage": "awaiting_identity_check",
                }
            elif kind == "toy":
                assert output == {"text": "Hello Ada"}
            else:
                assert output == {"approved": True}
