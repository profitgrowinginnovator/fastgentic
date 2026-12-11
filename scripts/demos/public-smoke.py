"""Real GitHub prepare/run from an unrelated cwd and an isolated native-only PATH."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import time

root = Path(__file__).resolve().parents[2]
candidate = Path(sys.argv[1]).resolve()
node = shutil.which("node")
ollama = shutil.which("ollama")
if not node or not ollama:
    raise SystemExit("Publisher browser tooling and the documented Ollama prerequisite are required")
home = Path(tempfile.mkdtemp(prefix="fastgentic-public-demo-home-"))
binary = home / "bin"
binary.mkdir()
shutil.copy2(candidate, binary / "fastgentic")
(binary / "ollama").symlink_to(Path(ollama).resolve())
cwd = home / "unrelated-working-directory"
cwd.mkdir()
env = {"HOME": str(home), "PATH": str(binary) + ":/usr/bin:/bin", "TMPDIR": str(home)}
catalog = json.loads((root / "scripts/demos/catalog.json").read_text())["demos"]
children = []
# Browser automation is external tooling, not a runtime dependency. Copy only
# standalone drivers and Playwright outside the disposable checkout so genuine
# CLI/services cannot accidentally succeed by reading source/build outputs.
tooling = Path(tempfile.mkdtemp(prefix="fastgentic-public-browser-tools-"))
(tooling / "scripts/demos").mkdir(parents=True)
(tooling / "sdk/node_modules").mkdir(parents=True)
(tooling / "sdk/package.json").write_text("{}")
for package in ("playwright", "playwright-core"):
    shutil.copytree(root / "sdk/node_modules" / package, tooling / "sdk/node_modules" / package)
for entry in catalog:
    shutil.copy2(root / "scripts/demos" / entry["browser"], tooling / "scripts/demos" / entry["browser"])
checkout_mode = stat.S_IMODE(root.stat().st_mode)
checkout_disabled = False

def cli(*args, timeout=1200):
    result = subprocess.run([str(binary / "fastgentic"), "--json", "demo", *args], cwd=cwd, env=env,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout, text=True)
    if result.returncode:
        raise RuntimeError(result.stderr[-2000:])
    return json.loads(result.stdout)

def start(entry, resume=None):
    demo = entry["id"]
    sessions = home / ".fastgentic/demos" / demo / "sessions"
    before = set(sessions.iterdir()) if sessions.exists() else set()
    log = (home / f"{demo}-{len(children)}.log").open("ab")
    args = [str(binary / "fastgentic"), "demo", "run", demo, "--no-open"]
    if resume:
        args += ["--resume", resume.name]
    launched_ns = time.time_ns()
    child = subprocess.Popen(args, cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=log, stderr=log,
                             start_new_session=True)
    children.append((child, log))
    deadline = time.monotonic() + 900
    while time.monotonic() < deadline:
        if child.poll() is not None:
            raise RuntimeError(f"{demo} exited before readiness; private diagnostics: {home}")
        selected = [resume] if resume else list(set(sessions.iterdir()) - before) if sessions.exists() else []
        if len(selected) == 1:
            session = selected[0]
            installed = json.loads((session / "session.json").read_text()) if (session / "session.json").exists() else None
            if installed:
                version = home / ".fastgentic/demos" / demo / "versions" / installed["installation"]
                lock = json.loads((version / "installation.json").read_text())
                services = lock["manifest"]["services"]
                if all((session / (s["id"] + ".ready.json")).exists()
                       and (session / (s["id"] + ".ready.json")).stat().st_mtime_ns >= launched_ns for s in services):
                    for service in services:
                        # Qualification aliases only; normal services use the original descriptors.
                        shutil.copyfile(session / (service["id"] + ".launch.json"), session / (service["id"] + "-launch.json"))
                    if demo == "network":
                        shutil.copyfile(session / "website.launch.json", session / "launch.json")
                    return child, session, installed
        time.sleep(0.2)
    raise RuntimeError(f"{demo} readiness timed out; private diagnostics: {home}")

def stop(child):
    if child.poll() is not None:
        raise RuntimeError("Owned supervisor exited unexpectedly")
    child.send_signal(signal.SIGINT)
    child.wait(timeout=45)
    if child.returncode:
        raise RuntimeError("Owned supervisor did not stop cleanly")

try:
    if os.environ.get("GITHUB_ACTIONS") == "true":
        if not os.environ.get("GITHUB_RUN_ID") or Path(os.environ.get("GITHUB_WORKSPACE", "")).resolve() != root:
            raise RuntimeError("Checkout isolation requires the disposable GitHub Actions workspace")
        # CI checks out source for publishing. Deny access while exercising the
        # installed application, then restore it even when qualification fails.
        # Never change permissions on a user's normal development checkout.
        root.chmod(0)
        checkout_disabled = True
    first_network = None
    conveyancing_live = None
    for entry in catalog:
        demo = entry["id"]
        source = f"github:profitgrowinginnovator/fastgentic@main:{entry['manifest']}"
        # Raw GitHub can take a short time to expose a newly committed index.
        for attempt in range(4):
            try:
                prepared = cli("prepare", source, "--yes")
                break
            except RuntimeError as error:
                if "artifacts not yet available" not in str(error) or attempt == 3:
                    raise
                time.sleep(15)
        if prepared["commit"] != os.environ["GITHUB_SHA"]:
            raise RuntimeError("Main advanced during qualification; wait for the newer snapshot's publication")
        repeated = cli("prepare", source, "--yes")
        if repeated.get("cache") != "verified" or repeated["version"] != prepared["version"]:
            raise RuntimeError("Repeated public preparation did not reuse the exact verified installation")
        child, session, record = start(entry)
        subprocess.run([node, str(tooling / "scripts/demos" / entry["browser"]), str(session)], cwd=tooling, check=True, timeout=900)
        if demo == "network":
            other, second, second_record = start(entry)
            if session == second or set(record["ports"].values()) & set(second_record["ports"].values()):
                raise RuntimeError("Concurrent sessions reused identity or ports")
            a = (session / "credentials/website/operator").read_bytes()
            b = (second / "credentials/website/operator").read_bytes()
            if hashlib.sha256(a).digest() == hashlib.sha256(b).digest():
                raise RuntimeError("Concurrent sessions reused a credential")
            stop(other)
            first_network = (entry, session, record)
        if demo == "conveyancing":
            conveyancing_live = (child, entry, session, record)
            continue
        if demo == "travel":
            peer, peer_entry, peer_session, peer_record = conveyancing_live
            if peer.poll() is not None or set(peer_record["ports"].values()) & set(record["ports"].values()):
                raise RuntimeError("Concurrent travel/conveyancing lost isolation or readiness")
            stop(peer)
            restarted, retained, restored = start(peer_entry, peer_session)
            if restored != peer_record or retained != peer_session:
                raise RuntimeError("Conveyancing resume changed its original pins after travel preparation")
            stop(restarted)
            print(json.dumps({"demo":"conveyancing","passed":True,"repeat_prepare":"verified-cache",
                              "concurrent_with_travel":True,"original_pin_resume":True,
                              "commit":peer_record["commit"],"installation":peer_record["installation"]}),flush=True)
        stop(child)
        resumed, retained, retained_record = start(entry, session)
        if retained != session or retained_record != record:
            raise RuntimeError("Resume changed the original immutable pins or port record")
        if not cli("doctor", demo)["verified"]:
            raise RuntimeError("Installed snapshot failed authenticated doctor verification")
        stop(resumed)
        print(json.dumps({"demo": demo, "passed": True, "commit": record["commit"],
                          "installation": record["installation"], "repeat_prepare": "verified-cache",
                          "fresh_private_session": True, "original_pin_resume": True,
                          "cwd": "unrelated directory", "runtime_path": "native CLI + Ollama + system tools"}), flush=True)
    # Preparing every other demo must not alter the first demo's retained record.
    entry, session, record = first_network
    resumed, retained, after = start(entry, session)
    if after != record:
        raise RuntimeError("Preparing other demos changed the first demo's pinned session")
    stop(resumed)
    print(json.dumps({"public_github_smoke": "passed", "demos": len(catalog),
                      "concurrent_network_sessions": 2, "cross_demo_pin_isolation": True,
                      "source_checkout_access_disabled": checkout_disabled,
                      "private_evidence": str(home)}), flush=True)
finally:
    # Restore before cleanup so an unexpected child failure cannot leave the CI
    # workspace unreadable for later steps or post-job artifact/cache handling.
    if checkout_disabled:
        root.chmod(checkout_mode)
    for child, log in reversed(children):
        if child.poll() is None:
            child.send_signal(signal.SIGINT)
            try:
                child.wait(timeout=45)
            except subprocess.TimeoutExpired:
                os.killpg(child.pid, signal.SIGKILL)
                child.wait(timeout=5)
        log.close()
