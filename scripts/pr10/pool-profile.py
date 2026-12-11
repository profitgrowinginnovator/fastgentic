"""Run a signed execution-store transaction through a one-connection TLS pool."""
import json
import os
from pathlib import Path
import runpy
import select
import shlex
import socket
import subprocess
import tempfile

test = runpy.run_path(str(Path(__file__).with_name("broker-profile.py")))
pg, suite = test["pg"], test["suite"]


def check(work, db):
    state = work / "binding"
    config = json.loads((state / "config.json").read_bytes())
    with socket.socket() as reserve:
        reserve.bind(("127.0.0.1", 0))
        port = reserve.getsockname()[1]
    address = f"127.0.0.1:{port}"
    config["endpoint"] = address
    pg["write"](state / "config.json", config)
    source = Path(__file__).with_name("postgres-baseline.py").read_text()
    ssh_config = Path(os.environ["LIMA_HOME"]) / "enterprise/ssh.config"
    pool = subprocess.Popen(
        [
            "ssh",
            "-T",
            "-o",
            "ControlMaster=no",
            "-o",
            "ControlPath=none",
            "-o",
            "ExitOnForwardFailure=yes",
            "-F",
            ssh_config,
            "-L",
            f"{address}:127.0.0.1:49371",
            "lima-enterprise",
            "sudo -u postgres python3 -c " + shlex.quote(source) + " --serve",
        ],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        text=True,
    )
    try:
        pool.stdin.write(json.dumps([db, (state / "password").read_text()]) + "\n")
        pool.stdin.flush()
        assert (
            select.select([pool.stdout], [], [], 90)[0]
            and pool.stdout.readline().strip() == "READY"
        )
        scopes = ["fs:execution-store", "execution-store.manage"]
        route = dict(
            capability="execution-store",
            contract="local.execution-store@1",
            files=[
                dict(
                    scope=scopes[0],
                    path=str(state),
                    guest_path="/binding",
                    read_only=True,
                )
            ],
            max_grants=[*scopes, "tcp:connect:" + address],
            provider_transport=dict(endpoint=address, required_scopes=scopes),
        )
        key = work / "fixture.key"
        subprocess.run(
            ["openssl", "genpkey", "-algorithm", "ED25519", "-out", key],
            check=True,
            timeout=30,
        )
        wasm = pg["out"] / "durable-profile/infrastructure.wasm"
        deployment = test["sign"](
            work,
            key,
            {
                "worker": dict(
                    tenant="acme", actor="worker", scopes=["invoke:state", *scopes]
                )
            },
            "signed",
            wasm,
            {"state": route},
            json.loads((wasm.parent / "lock.json").read_bytes()),
        )
        pg["write"](work / "deployment.json", deployment)
        pg["write"](work / "input", {"op": "health"})
        cmd = [
            pg["candidate_host"](),
            "run",
            work / "deployment.json",
            "worker",
            "state",
            route["contract"],
            work / "input",
        ]
        for _ in range(2):
            reply = json.loads(subprocess.check_output(cmd, timeout=150))
            assert (
                reply["type"] == "health"
                and reply["value"]["ready"]
                and reply["value"]["schema"] == 1
            )
            # The sole backing session stays open between independent host processes.
            backend = pg["admin"](
                f"SELECT pid FROM pg_stat_activity WHERE datname='{db}' AND usename='{db}'"
            )
            assert backend.isdigit(), backend
            if _:
                assert backend == previous
            previous = backend
        print(
            "Two cold signed invocations shared PostgreSQL backend PID",
            backend.decode(),
            flush=True,
        )
    finally:
        pool.stdin.close()
        try:
            pool.wait(timeout=30)
        except subprocess.TimeoutExpired:
            pool.kill()
            pool.wait(timeout=5)
    assert pool.returncode == 0


if __name__ == "__main__":
    os.umask(0o077)
    with tempfile.TemporaryDirectory(dir=pg["out"]) as tmp:
        work = Path(tmp)
        with suite["fixture"](work / "binding") as db:
            check(work, db)
