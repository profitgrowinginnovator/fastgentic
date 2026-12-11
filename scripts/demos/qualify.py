"""Build-time browser qualification of actual public packages; never an end-user launcher."""
import json
import os
from pathlib import Path
import shutil
import signal
import socket
import subprocess
import tempfile
import time

root = Path(__file__).resolve().parents[2]
packages = Path(__import__("sys").argv[1]).resolve()
cli = (packages / "travel/bin/fastgentic").resolve()
ollama = shutil.which("ollama")
if not ollama:
    raise SystemExit("Install pinned Ollama before publisher qualification")
catalog = json.loads((root / "scripts/demos/catalog.json").read_text())
for entry in catalog["demos"]:
    demo, browser = entry["id"], entry["browser"]
    manifest = json.loads((root / entry["manifest"]).read_text())
    session = Path(tempfile.mkdtemp(prefix=f"fastgentic-{demo}-qualification-"))
    children, logs, sockets, ports = [], [], [], {}
    try:
        for name in [s["id"] for s in manifest["services"]] + manifest.get("private_ports", []):
            listener = socket.socket()
            listener.bind(("127.0.0.1", 0))
            sockets.append(listener)
            ports[name] = listener.getsockname()[1]
        declarations = packages / demo / "private-ports.json"
        if declarations.exists():
            missing = set(json.loads(declarations.read_text())) - set(ports)
            if missing:
                raise RuntimeError(f"Manifest omits factory endpoint bindings: {sorted(missing)}")
        for listener in sockets:
            listener.close()
        for service in manifest["services"]:
            ready = session / (service["id"] + ".ready.json")
            descriptor = dict(schema_version=1, session=str(session), assets=str(packages / demo),
                              config=str(packages / demo / service["config"]), runtime=str(cli),
                              ports=ports, service=service["id"], ready_file=str(ready),
                              models=manifest["models"], ollama=str(Path(ollama).resolve()),
                              model_cache=str(root / "target/pr-07/embedding-models"))
            launch = session / (service["id"] + "-launch.json")
            launch.write_text(json.dumps(descriptor))
            launch.chmod(0o600)
            if demo == "network":
                (session / "launch.json").write_text(json.dumps(descriptor))
            log = (session / (service["id"] + ".log")).open("ab")
            logs.append(log)
            child = subprocess.Popen([str(packages / demo / service["artifact"]), "demo-service", str(launch)],
                                     env={"PATH": "/usr/bin:/bin"}, stdin=subprocess.DEVNULL,
                                     stdout=log, stderr=log, start_new_session=True)
            children.append(child)
            deadline = time.monotonic() + service["readiness_seconds"]
            while not ready.exists():
                if any(p.poll() is not None for p in children) or time.monotonic() > deadline:
                    raise RuntimeError(f"{demo}/{service['id']} readiness failed; private evidence: {session}")
                time.sleep(0.2)
            actual = json.loads(ready.read_text())
            if actual.get("ready") is not True or actual.get("port") != ports[service["id"]]:
                raise RuntimeError("Worker readiness did not match its allocated listener")
        subprocess.run(["node", str(root / "scripts/demos" / browser), str(session)], check=True, timeout=900)
        for extra in entry.get("extra_browsers", []):
            subprocess.run(["node", str(root / "scripts/demos" / extra), str(session)], check=True, timeout=3600)
        if demo == "conveyancing":
            deadline = time.monotonic() + 300
            audit = session / "workspace/transport-audit.jsonl"
            while True:
                events = [json.loads(line) for line in audit.read_text().splitlines()] if audit.exists() else []
                if any(event.get("kind") == "enquiry" and event.get("phase") == "receipt" for event in events):
                    break
                if any(p.poll() is not None for p in children) or time.monotonic() > deadline:
                    raise RuntimeError("Actual approved-enquiry carrier did not obtain its signed cross-firm receipt")
                time.sleep(0.5)
        if entry.get("full_qualification"):
            # This is an automation adapter, not a different application/runtime.
            # Pause only the owned website while the original full browser driver
            # continues this case; then restore the ordinary standalone service.
            website = children.pop()
            os.killpg(website.pid, signal.SIGINT)
            try:
                website.wait(timeout=10)
            except subprocess.TimeoutExpired:
                os.killpg(website.pid, signal.SIGKILL)
                website.wait(timeout=5)
            subprocess.run(["node", str(root / "scripts/demos" / entry["full_qualification"]),
                            str(session / "website-launch.json")], check=True, timeout=3900)
            (session / "website.ready.json").unlink(missing_ok=True)
            last = manifest["services"][-1]
            child = subprocess.Popen([str(packages / demo / last["artifact"]), "demo-service", str(session / "website-launch.json")],
                                     env={"PATH": "/usr/bin:/bin"}, stdin=subprocess.DEVNULL,
                                     stdout=logs[-1], stderr=logs[-1], start_new_session=True)
            children.append(child)
            deadline = time.monotonic() + last["readiness_seconds"]
            while not (session / "website.ready.json").exists():
                if child.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError("Ordinary website failed to resume the completed native-factory case")
                time.sleep(0.2)
        print(json.dumps(dict(demo=demo, passed=True, private_evidence=str(session),
                              service_path="/usr/bin:/bin; no Node/Python/Bun installation used")), flush=True)
    finally:
        for child in reversed(children):
            try:
                os.killpg(child.pid, signal.SIGINT)
            except ProcessLookupError:
                pass
        for child in reversed(children):
            try:
                child.wait(timeout=5)
            except subprocess.TimeoutExpired:
                os.killpg(child.pid, signal.SIGKILL)
                child.wait(timeout=5)
        for log in logs:
            log.close()
