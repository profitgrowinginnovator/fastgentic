"""Verify a PostgreSQL certificate inside a signed native WASI P3 component."""
from pathlib import Path
import json
import os
import subprocess
import tempfile
import runpy

base = runpy.run_path(str(Path(__file__).with_name("probe-egress.py")))
root, out, dev, host, sha, write, package = (
    base[k] for k in ["root", "out", "dev", "host", "sha", "write", "package"]
)


def check(work):
    component = out / "native-tls/fastgentic-postgres-egress-probe.wasm"
    cert = (out / "server.der").read_bytes()
    key = work / "key"
    subprocess.run(
        ["openssl", "genpkey", "-algorithm", "ED25519", "-out", key],
        check=True,
        timeout=10,
    )
    other = work / "other.der"
    subprocess.run(
        [
            "openssl",
            "req",
            "-x509",
            "-key",
            key,
            "-subj",
            "/CN=Unrelated",
            "-days",
            "1",
            "-outform",
            "DER",
            "-out",
            other,
        ],
        check=True,
        timeout=10,
    )
    trust = work / "trust"
    trust.mkdir()
    permissions = ["tcp:connect:127.0.0.1:49370", "fs:db-trust"]
    write(work / "lock", dict(composed=sha(component)))
    write(
        work / "binding",
        dict(
            execution_limits=dict(fuel=200000000,deadline_ms=30000,dispatch_depth=4),
            identities={
                "operator": dict(
                    tenant="acme", actor="operator", scopes=permissions + ["invoke:sql"]
                )
            },
            routes={
                "sql": dict(
                    capability="sql",
                    contract="postgres.tls-probe@1",
                    max_grants=permissions,
                    files=[
                        dict(
                            scope="fs:db-trust",
                            path=str(trust),
                            guest_path="/trust",
                            read_only=True,
                        )
                    ],
                )
            },
        ),
    )
    package(
        component,
        work / "lock",
        work / "binding",
        key,
        "test",
        "acme",
        4102444800000,
        work / "signed",
    )
    write(work / "input", {})
    for valid, data in [(True, cert), (False, other.read_bytes())]:
        (trust / "db.der").write_bytes(data)
        p = subprocess.run(
            [
                host,
                "run",
                work / "signed/deployment.json",
                "operator",
                "sql",
                "postgres.tls-probe@1",
                work / "input",
            ],
            text=True,
            capture_output=True,
            timeout=120,
            env={**os.environ, "RAYON_NUM_THREADS": "4"},
        )
        print(
            "trusted" if valid else "unrelated",
            p.returncode,
            p.stdout.strip(),
            p.stderr.strip(),
            flush=True,
        )
        if valid:
            assert p.returncode == 0 and json.loads(p.stdout) == {
                "postgres_tls_verified": True
            }
        else:
            assert (
                p.returncode == 1
                and json.loads(p.stderr.splitlines()[-1])["code"] == "unavailable"
            )
    print("host", sha(host), "TLS component", sha(component))


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        check(Path(tmp))
