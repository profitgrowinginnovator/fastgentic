"""Run PR-10 provider cases serially, retaining commands, exit status and binary pins."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

root = Path(__file__).resolve().parents[2]
out = root / "target/pr-10"
python = sys.executable
commands = {
    "invoice": [python, "scripts/pr10/postgres-profile.py", "--pg-state"],
    "pool": [python, "scripts/pr10/pool-profile.py"],
    "store": [python, "scripts/pr10/store-conformance.py"],
    "health": [
        python,
        "scripts/cargo-v4.py",
        "test",
        "--release",
        "-p",
        "fastgentic-kernel",
        "--test",
        "local_profile",
        "--locked",
        "--offline",
        "signed_future_and_released_health",
        "--",
        "--ignored",
        "--exact",
        "--nocapture",
    ],
    "identity-contract": [python, "scripts/pr10/identity-contract.py"],
    "vault": [python, "scripts/pr10/vault-profile.py", "--enterprise"],
    "broker": [python, "scripts/pr10/broker-profile.py", "--enterprise"],
    "identity": [python, "scripts/pr10/identity-profile.py", "--enterprise"],
    "review": [
        str(root / "target/pr-08/venv/bin/python"),
        "-u",
        "scripts/pr10/review-profile.py",
    ],
    "round-trip": [
        python,
        "scripts/cargo-v4.py",
        "test",
        "--release",
        "-p",
        "fastgentic-kernel",
        "--test",
        "local_profile",
        "--locked",
        "--offline",
        "enterprise_profile_definition_round_trip",
        "--",
        "--ignored",
        "--exact",
        "--nocapture",
    ],
    "isolation": [
        python,
        "scripts/pr10/probe-egress.py",
        "--candidate",
        str(out / "release-candidate/fastgentic-host"),
        "--provider-file",
    ],
}


def verify(pins):
    for name, sha in pins.items():
        with (out / "release-candidate" / name).open("rb") as binary:
            if hashlib.file_digest(binary, "sha256").hexdigest() != sha:
                raise RuntimeError("binary digest changed: " + name)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("cases", nargs="*")
    options = cli.parse_args()
    cases = options.cases or list(commands)
    if set(cases) - commands.keys():
        cli.error("unknown case; available cases: " + ", ".join(commands))
    base = Path(tempfile.mkdtemp(prefix="qualification-", dir=out))
    print(base, flush=True)
    pins = json.loads(
        (root / "docs/evidence/pr-10/qualification-binaries.json").read_bytes()
    )
    results = []
    for name in cases:
        verify(pins)
        start = time.monotonic()
        with (base / f"{name}.log").open("w") as log:
            try:
                rc = subprocess.run(
                    commands[name],
                    cwd=root,
                    env={
                        **os.environ,
                        "PYTHONUNBUFFERED": "1",
                        "RAYON_NUM_THREADS": "4",
                    },
                    timeout=3600,
                    stdout=log,
                    stderr=subprocess.STDOUT,
                ).returncode
            except subprocess.TimeoutExpired:
                rc = 124
        verify(pins)
        results.append(
            dict(
                case=name,
                command=commands[name],
                exit=rc,
                seconds=round(time.monotonic() - start, 2),
            )
        )
        (base / "results.json").write_text(
            json.dumps(dict(binaries=pins, cases=results), indent=2) + "\n"
        )
        print(name, rc, results[-1]["seconds"], flush=True)
    return int(any(case["exit"] for case in results))


if __name__ == "__main__":
    raise SystemExit(main())
