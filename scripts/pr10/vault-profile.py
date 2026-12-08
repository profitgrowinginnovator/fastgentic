"""Qualify the composed secrets provider against the disposable Transit fixture."""
import json
import os
from pathlib import Path
import ssl
import subprocess
import runpy
import tempfile

pg = runpy.run_path(str(Path(__file__).with_name("postgres-profile.py")))
root, host, out, sha, write, package = (
    pg[k] for k in ("root", "host", "out", "sha", "write", "package")
)


def bind_client(work, wasm, address, ca, token, host=host):
    binding = work / "binding"
    binding.mkdir()
    (binding / "ca.der").write_bytes(ssl.PEM_cert_to_DER_cert(ca.read_text()))
    (binding / "token").write_text(token)

    def configure(version):
        write(
            binding / "config.json",
            dict(
                tenant="acme",
                endpoint=address,
                server_name="localhost",
                keys={"invoice": dict(transit_name="acme", version=version)},
            ),
        )

    configure(1)
    key = work / "release.key"
    subprocess.run(
        ["openssl", "genpkey", "-algorithm", "ED25519", "-out", key],
        check=True,
        timeout=10,
    )
    grants = ["fs:secrets", "secret:invoice"]
    write(
        work / "routes.json",
        dict(
            identities={
                "worker": dict(
                    tenant="acme", actor="worker", scopes=["invoke:secrets", *grants]
                )
            },
            execution_limits=dict(fuel=400000000, deadline_ms=60000, dispatch_depth=8),
            routes={
                "secrets": dict(
                    capability="secrets",
                    contract="local.secrets@1",
                    max_grants=[*grants, "tcp:connect:" + address],
                    files=[
                        dict(
                            scope="fs:secrets",
                            path=str(binding),
                            guest_path="/binding",
                            read_only=True,
                        )
                    ],
                    provider_transport=dict(endpoint=address, required_scopes=grants),
                )
            },
        ),
    )
    target = work / "signed"
    package(
        wasm,
        wasm.parent / "lock.json",
        work / "routes.json",
        key,
        "fixture",
        "acme",
        4102444800000,
        target,
    )

    def invoke(request, expected=None):
        write(work / "request.json", request)
        result = subprocess.run(
            [
                host,
                "run",
                target / "deployment.json",
                "worker",
                "secrets",
                "local.secrets@1",
                work / "request.json",
            ],
            cwd=root,
            env={**os.environ, "RAYON_NUM_THREADS": "4"},
            text=True,
            capture_output=True,
            timeout=90,
        )
        if expected:
            assert (
                result.returncode == 1
                and json.loads(result.stderr.splitlines()[-1])["code"] == expected
            ), result.stderr
            print(request["op"], request["name"], expected, flush=True)
            return
        assert result.returncode == 0, result.stderr
        return json.loads(result.stdout)

    return configure, invoke


if __name__ == "__main__":
    os.umask(0o077)
    import argparse

    parser = argparse.ArgumentParser()
    parser.add_argument("--enterprise", action="store_true")
    enterprise = parser.parse_args().enterprise
    host = pg["candidate_host"]() if enterprise else host
    if not enterprise:
        assert (
            sha(host)
            == "bcd479d5cadd0743f98c3ee14b94a8d13bace325ad66352e2bad628d465f2bb3"
        )
    wasm = pg["build"](review=True) if enterprise else pg["build"](vault=True)
    fixture = runpy.run_path(str(Path(__file__).with_name("vault-transit.py")))
    with tempfile.TemporaryDirectory() as temp:
        fixture["check"](
            Path(temp),
            lambda *args: bind_client(Path(temp), wasm, *args, host=host),
            ttl_seconds=900 if enterprise else 300,
        )
    print("host", sha(host), "signed infrastructure", sha(wasm), flush=True)
