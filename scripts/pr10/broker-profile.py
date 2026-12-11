"""Run signed application queue and object operations and verify the independent records."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import ssl
import subprocess
import tempfile

suite = runpy.run_path(str(Path(__file__).with_name("store-conformance.py")))
pg = suite["pg"]
out, write, sha = (pg[k] for k in ("out", "write", "sha"))
broker = runpy.run_path(str(Path(__file__).with_name("jetstream.py")))


def sign(work, key, ids, name, component, routes, pins):
    folder = work / name
    write(work / "pins", pins)
    write(
        work / "routes",
        dict(
            routes=routes,
            identities=ids,
            execution_limits=dict(fuel=600000000, deadline_ms=60000, dispatch_depth=8),
        ),
    )
    pg["package"](
        component,
        work / "pins",
        work / "routes",
        key,
        "local",
        "acme",
        4102444800000,
        folder,
    )
    config = json.loads((folder / "deployment.json").read_bytes())
    for route in config["routes"].values():
        for field in ("component", "release"):
            route[field] = str(folder / route[field])
    return config


def qualify(work, wasm, state, database, address, ca, password, cli):
    routes = {}

    def route(name, capability, contract, binding, endpoint, scopes):
        routes[name] = dict(
            capability=capability,
            contract=contract,
            max_grants=[*scopes, "tcp:connect:" + endpoint],
            files=[
                dict(
                    scope=scopes[0],
                    path=str(binding),
                    guest_path="/binding",
                    read_only=True,
                )
            ],
            provider_transport=dict(endpoint=endpoint, required_scopes=scopes),
        )

    manage = ["fs:execution-store", "execution-store.manage"]
    route(
        "state",
        "execution-store",
        "local.execution-store@1",
        state,
        pg["endpoint"],
        manage,
    )
    grants = []
    for name in ("queue", "artifacts"):
        binding = work / name
        binding.mkdir()
        (binding / "ca.der").write_bytes(ssl.PEM_cert_to_DER_cert(ca.read_text()))
        pg["write_binding_password"](binding, password)
        write(
            binding / "config.json",
            dict(
                tenant="acme",
                endpoint=address,
                server_name="localhost",
                user="acme",
                bucket="ARTIFACTS",
                queue="FGWORK",
            ),
        )
        route(name, name, f"local.{name}@1", binding, address, ["fs:" + name])
        grants.extend(["invoke:" + name, "fs:" + name])
    ids = dict(
        store=dict(tenant="acme", actor="store", scopes=["invoke:state", *manage]),
        worker=dict(tenant="acme", actor="worker", scopes=["invoke:app", *grants]),
    )
    key = work / "fixture.key"
    subprocess.run(
        ["openssl", "genpkey", "-algorithm", "ED25519", "-out", key],
        check=True,
        timeout=10,
    )

    infra = sign(
        work,
        key,
        ids,
        "infra",
        wasm,
        routes,
        json.loads((wasm.parent / "lock.json").read_bytes()),
    )
    app = out / "fixtures/kernel-fixture.wasm"
    apps = sign(
        work,
        key,
        ids,
        "application",
        app,
        dict(app=dict(capability="app", contract="test.app@1", max_grants=grants)),
        dict(composed=sha(app)),
    )
    apps["routes"]["app"]["infrastructure"] = False
    infra["routes"].update(apps["routes"])
    direct = work / "direct.json"
    write(direct, infra)
    write(work / "probe", {"op": "next"})
    response = subprocess.run(
        [
            pg["candidate_host"](),
            "run",
            direct,
            "worker",
            "queue",
            "local.queue@1",
            work / "probe",
        ],
        capture_output=True,
        text=True,
        timeout=90,
        env={**os.environ, "RAYON_NUM_THREADS": "4"},
    )
    assert response.returncode == 0, (response.stderr, response.stdout)
    infra["execution_store"] = dict(
        route="state",
        identity="store",
        contract="local.execution-store@1",
        policy_ref="local",
    )
    deployment = work / "deploy.json"
    write(deployment, infra)

    def operation(name, request):
        write(
            work / "request",
            dict(test="provider-contract", route=name, request=request),
        )
        cmd = [
            pg["candidate_host"](),
            "run",
            deployment,
            "worker",
            "app",
            "test.app@1",
            work / "request",
        ]
        result = subprocess.run(
            cmd,
            text=True,
            capture_output=True,
            timeout=90,
            env={**os.environ, "RAYON_NUM_THREADS": "4"},
        )
        assert result.returncode == 0, (result.stderr, result.stdout)
        record = json.loads(result.stdout)
        assert record["status"] == "completed", record
        output = record["output_json"]
        print(name, request["op"], output, flush=True)
        return json.loads(output) if isinstance(output, str) else output

    payload = dict(id="invoice", data_hex="00ff21")
    for _ in range(2):
        assert operation("queue", dict(op="enqueue", **payload)) == dict(id="invoice")
        assert operation("queue", dict(op="next")) == payload
    assert operation("queue", dict(op="ack", id="invoice")) == dict(id="invoice")
    assert operation("queue", dict(op="next")) is None
    data = b"\0signed application object\xff"
    digest = hashlib.sha256(data).hexdigest()
    assert operation("artifacts", dict(op="put", data_hex=data.hex())) == dict(
        digest=digest, bytes=len(data)
    )
    assert operation("artifacts", dict(op="get", digest=digest)) == dict(
        data_hex=data.hex()
    )
    cli(
        "object",
        "get",
        "ARTIFACTS",
        digest,
        "-O",
        str(work / "body"),
        "--no-progress",
        "--force",
    )
    assert (work / "body").read_bytes() == data
    external = (work / "source").read_bytes()
    external_id = hashlib.sha256(external).hexdigest()
    assert operation("artifacts", dict(op="put", data_hex=external.hex())) == dict(
        digest=external_id, bytes=len(external)
    )
    assert operation("artifacts", dict(op="get", digest=external_id)) == dict(
        data_hex=external.hex()
    )
    count = pg["admin"](
        "SELECT count(*) FROM fastgentic_state.effects WHERE state='receipt'", database
    )
    assert count == b"10", count
    print(
        "independent PostgreSQL receipts",
        count.decode(),
        "infra",
        sha(wasm),
        "host",
        sha(pg["candidate_host"]()),
        flush=True,
    )


if __name__ == "__main__":
    os.umask(0o077)
    import argparse

    parser = argparse.ArgumentParser()
    parser.add_argument("--enterprise", action="store_true")
    wasm = (
        pg["build"](review=True)
        if parser.parse_args().enterprise
        else pg["build"](broker=True)
    )
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        work = Path(tmp)
        with suite["fixture"](work / "state") as database:
            broker["check"](
                work, lambda *args: qualify(work, wasm, work / "state", database, *args)
            )
