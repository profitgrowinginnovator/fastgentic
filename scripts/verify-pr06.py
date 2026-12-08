"""Build and exercise the invoice application against the local profile."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

root = Path(__file__).resolve().parents[1]
out = root / "target/pr-06/evidence"
out.mkdir(exist_ok=True, parents=True)
dev = Path(os.environ.get("P3_DEV_ROOT", "/private/tmp/fastgentic-p3-qualification"))
cargo = [sys.executable, "scripts/cargo-v4.py"]
locked = ["--locked", "--offline"]
test_profile = ["--release"] if os.environ.get("P3_PROBE_PROFILE") == "release" else []
commands = []


def run(name, args, timeout=480):
    start = time.monotonic()
    with (out / (name + ".log")).open("w") as log:
        result = subprocess.run(args, cwd=root, stdout=log, stderr=subprocess.STDOUT,
                                timeout=timeout)
    commands.append(dict(name=name, command=list(map(str, args)), exit=result.returncode,
                         seconds=round(time.monotonic() - start, 3)))
    (out / "commands.json").write_text(json.dumps(commands, indent=2) + "\n")
    print(name, result.returncode, flush=True)
    result.check_returncode()


run("format", cargo + ["fmt", "--all", "--", "--check"])
run("profiles", [sys.executable, "scripts/build-infrastructure.py"])
run("build", [sys.executable, "scripts/build-invoice.py"], timeout=720)
run("host", cargo + ["build", "-p", "fastgentic-host", *locked])
run("release", [sys.executable, "scripts/probe-invoice-release.py"], timeout=840)
run("invalid", [sys.executable, "scripts/test-invoice-definition.py"])
run("invoice", cargo + ["test", *test_profile, "-p", "fastgentic-kernel", "--test", "invoice", *locked,
                        "--", "--nocapture"])
run("guest-clippy", cargo + ["clippy", "-p", "fastgentic-records", "-p", "fastgentic-router",
                             "-p", "fastgentic-sqlite-provider", "--target", "wasm32-wasip3",
                             *locked, "--", "-D", "warnings"])
run("native-clippy", cargo + ["clippy", "-p", "fastgentic-compiler", "-p", "fastgentic-kernel",
                              "--all-targets", *locked, "--", "-D", "warnings"])
run("compiler-regression", [sys.executable, "scripts/verify-pr03.py"])
run("store-regression", cargo + ["test", *test_profile, "-p", "fastgentic-kernel", "--test", "execution_store",
                                 *locked])
run("profile-regression", cargo + ["test", *test_profile, "-p", "fastgentic-kernel", "--test", "local_profile",
                                   *locked])
component = root / "target/pr-06/application/application.wasm"
run("wit", [dev / "wasm-tools-1.264.0-aarch64-macos/wasm-tools", "component", "wit", component])
(out / "artifact.json").write_text(json.dumps(dict(bytes=component.stat().st_size,
        sha256=hashlib.sha256(component.read_bytes()).hexdigest()), indent=2) + "\n")
