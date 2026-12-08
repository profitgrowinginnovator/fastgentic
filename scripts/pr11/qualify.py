"""Offline local upgrade, wake, rollback and restore with the workspace release build."""
import errno
import hashlib
import json
import os
from pathlib import Path
import resource
import runpy
import shutil
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "deployment"))
import bundle
from local import operator_request

pack = runpy.run_path(str(root / "scripts/package-infrastructure.py"))["package"]
operator = root / "deployment/local.py"
native = root / "target/pr-11/runtime"
runtime = json.loads((native / "runtime.json").read_bytes())
if (
    hashlib.sha256((root / "Cargo.lock").read_bytes()).hexdigest()
    != runtime["lock_sha256"]
):
    raise ValueError("rebuild the PR-11 runtime from the current lockfile")
pins = runtime["binaries"]
profiles = json.loads((root / "deployment/profiles.json").read_bytes())

budget = dict(fuel=200000000, deadline_ms=60000, dispatch_depth=8)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write(path, data):
    path.write_text(json.dumps(data, sort_keys=True))


def stage(
    work,
    app,
    profile,
    key,
    label,
    endpoint=None,
    capability="app",
    contract="test.flow@1",
    permissions=("delegate:app", "invoke:app", "read:case"),
):
    info = profiles[profile]
    pg = info["store"] == "postgres"
    if pg != bool(endpoint):
        raise ValueError("PostgreSQL requires an explicit endpoint")
    folder = work / label
    folder.mkdir()
    source = folder / "payload"
    scope = "fs:execution-store" if pg else "fs:state"
    manage = ["execution-store.manage", scope]
    caps = list(permissions)
    identities = dict(
        engine=dict(
            actor="engine",
            tenant="acme",
            scopes=sorted(set(caps + ["invoke:" + capability])),
        ),
        store=dict(actor="store", tenant="acme", scopes=["invoke:state", *manage]),
    )
    binding = dict(
        capability="execution-store",
        contract="local.execution-store@1",
        max_grants=manage,
        files=[
            dict(
                scope=scope,
                path="../../bindings/postgres" if pg else "../../state",
                guest_path="/binding" if pg else "/data",
                read_only=pg,
            )
        ],
    )
    if pg:
        binding.update(
            max_grants=[*manage, "tcp:connect:" + endpoint],
            provider_transport=dict(endpoint=endpoint, required_scopes=manage),
        )
    wasm = root / info["component"]
    assert sha(wasm) == info["sha256"]
    for component, routes, dst in [
        (wasm, {"state": binding}, source),
        (
            app,
            {
                capability: dict(
                    capability=capability, contract=contract, max_grants=caps
                )
            },
            folder / "app",
        ),
    ]:
        write(folder / "lock.json", dict(composed=sha(component)))
        write(folder / "bindings.json", dict(routes=routes, identities=identities))
        pack(
            component,
            folder / "lock.json",
            folder / "bindings.json",
            key,
            "operations",
            "acme",
            4102444800000,
            dst,
        )
    app_pkg = folder / "app"
    shutil.copyfile(app_pkg / "infrastructure.wasm", source / "application.wasm")
    shutil.copyfile(app_pkg / f"{capability}.release.json", source / "app.release.json")
    config = json.loads((source / "deployment.json").read_bytes())
    config["routes"][capability] = dict(
        component="application.wasm", release="app.release.json"
    )
    config["execution_limits"] = {**budget, "fuel": 600000000} if pg else budget
    config["execution_store"] = dict(
        identity="store",
        route="state",
        contract="local.execution-store@1",
        policy_ref=profile,
    )
    write(source / "deployment.json", config)
    shutil.copyfile(native / "fastgentic-host", source / "fastgentic-host")
    shutil.copyfile(root / "deployment/README.md", source / "README.md")
    for tool in ("local.py", "bundle.py"):
        shutil.copyfile(root / "deployment" / tool, source / tool)
    return source


def main():
    # Positive OS denial control distinguishes offline operation from an unused network.
    with socket.socket() as probe:
        try:
            probe.connect(("127.0.0.1", 9))
        except OSError as exc:
            assert exc.errno in (errno.EPERM, errno.EACCES), exc
        else:
            raise AssertionError("network allowed")
    print("OS network denial confirmed", flush=True)
    for name, pin in pins.items():
        assert sha(native / name) == pin
        print(name, pin)
    base = root / "target/pr-11"
    base.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=base) as tmp:
        work = Path(tmp)
        key, pub = work / "sign.pem", work / "release.pub"
        subprocess.run(
            ["openssl", "genpkey", "-algorithm", "ED25519", "-out", key],
            check=True,
            timeout=10,
        )
        subprocess.run(
            ["openssl", "pkey", "-in", key, "-pubout", "-out", pub],
            check=True,
            timeout=10,
        )
        site = work / "site"
        versions = []
        apps = [
            root / "target/pr-09/child-fixture.wasm",
            root / "target/wasm32-wasip3/debug/kernel-fixture.wasm",
        ]
        assert sha(apps[0]) != sha(apps[1])
        for label, profile, app in [
            ("v1", "local", apps[0]),
            ("v2", "local", apps[1]),
            ("enterprise", "cloud", apps[0]),
            ("isolated", "sovereign", apps[0]),
        ]:
            source = stage(
                work,
                app,
                profile,
                key,
                label,
                None if profile == "local" else "127.0.0.1:49370",
            )
            layout = source.parent / "oci"
            version = bundle.build(source, layout, key)
            assert version == bundle.build(source, source.parent / "repeat", key)
            oras = subprocess.check_output(
                ["oras", "manifest", "fetch", "--oci-layout", str(layout) + ":release"],
                timeout=30,
            )
            assert bundle.digest(oras) == version
            installed = bundle.install(
                layout,
                (site if profile == "local" else work / profile) / "releases",
                pub,
            )
            assert installed.name == version and sha(
                installed / "application.wasm"
            ) == sha(app)
            assert bundle.install(layout, installed.parent, pub) == installed
            print(label, profile, "signed OCI", version, "app", sha(app), flush=True)
            if profile == "local":
                versions.append(version)
        v1, v2 = versions
        copied = work / "transported"
        subprocess.run(
            [
                "oras",
                "cp",
                "--from-oci-layout",
                "--to-oci-layout",
                str(work / "v1/oci") + ":release",
                str(copied) + ":release",
            ],
            check=True,
            timeout=30,
        )
        assert bundle.install(copied, work / "transport-check", pub).name == v1
        wrong = work / "wrong.pem"
        foreign = work / "foreign.pub"
        subprocess.run(
            ["openssl", "genpkey", "-algorithm", "ED25519", "-out", wrong],
            check=True,
            timeout=10,
        )
        subprocess.run(
            ["openssl", "pkey", "-in", wrong, "-pubout", "-out", foreign],
            check=True,
            timeout=10,
        )
        try:
            bundle.install(copied, work / "wrong-root", foreign)
        except subprocess.CalledProcessError:
            pass
        else:
            raise AssertionError("untrusted release root accepted")
        print("ORAS transfer retained signature; foreign root rejected", flush=True)
        layout = work / "v1/oci"
        target = layout / "blobs/sha256" / sha(apps[0])
        with target.open("r+b") as stream:
            stream.write(b"!")
        try:
            bundle.install(layout, work / "rejected", pub)
        except ValueError as exc:
            assert "digest" in str(exc)
        else:
            raise AssertionError("accepted tampered OCI")
        assert not any((work / "rejected").iterdir())
        print("tampered layer rejected before publication", flush=True)

        def cli(*args, location=site, failure=None):
            start = time.monotonic()
            result = subprocess.run(
                [sys.executable, operator, location, *args],
                capture_output=True,
                text=True,
                timeout=210,
            )
            print(
                *map(str, args[:2]),
                "exit",
                result.returncode,
                "seconds",
                round(time.monotonic() - start, 3),
                result.stdout.strip() or result.stderr.splitlines()[-1:],
                flush=True,
            )
            if failure:
                assert result.returncode and failure in result.stderr, result.stderr
            else:
                assert result.returncode == 0, result.stderr
            return json.loads(result.stdout) if result.stdout else None

        request = work / "request.json"

        def start(channel, payload):
            write(request, payload)
            return cli("run", channel, "engine", "app", "test.flow@1", request)

        cli("activate", v1)
        waiting = start("active", dict(test="spawn", grants=["read:case"]))
        assert waiting["status"] == "waiting"
        child = waiting["subscription"].removeprefix("child:")
        old_id = waiting["execution"]
        snapshot = work / "backup"
        backup_digest = cli("backup", snapshot)
        canary = start(v2, dict(test="checkpoint"))
        assert canary["status"] == "runnable" and (site / "active").read_text() == v1
        with sqlite3.connect(site / "state/executions.sqlite") as db:
            db.execute("CREATE INDEX pr11_ready_work ON executions(tenant,status)")
        cli("activate", v2)
        outcome = start("active", dict(test="identity"))
        assert outcome["status"] == "completed"
        with sqlite3.connect(site / "state/executions.sqlite") as db:
            records = dict(db.execute("select id,record from executions"))
            assert json.loads(records[old_id])["status"] == "waiting"
            assert json.loads(records[old_id])["application_digest"] == sha(apps[0])
            assert json.loads(records[outcome["execution"]])[
                "application_digest"
            ] == sha(apps[1])
        # Drain exactly the delegated child on v2, using its pinned v1 implementation.
        woken = cli("wake", "engine", "--limit", "1")
        assert (
            len(woken) == 1
            and woken[0]["execution"] == child
            and woken[0]["status"] == "completed"
        )
        assert json.loads(woken[0]["output_json"]) == ["invoke:app", "read:case"]
        cli("activate", v1)
        resumed = cli("wake", "engine")
        assert {r["execution"] for r in resumed} == {old_id, canary["execution"]}
        assert all(r["status"] == "completed" for r in resumed)
        assert cli("wake", "engine") == []
        with sqlite3.connect(site / "state/executions.sqlite") as db:
            assert db.execute(
                "SELECT count(*) FROM sqlite_schema WHERE name='pr11_ready_work'"
            ).fetchone() == (1,)
        print("schema-1 additive index survived application rollback", flush=True)
        timer = start("active", dict(test="checkpoint"))
        active = site / "releases" / v1
        config = json.loads((active / "deployment.json").read_bytes())
        now = int(time.time() * 1000)
        claim = operator_request(
            active,
            config,
            dict(
                op="claim",
                id=timer["execution"],
                revision=timer["revision"],
                owner="timer-fixture",
                now=now,
                lease_ms=120000,
            ),
        )["value"]
        operator_request(
            active,
            config,
            dict(
                op="commit",
                id=timer["execution"],
                revision=claim["revision"],
                fence=claim["fence"],
                owner="timer-fixture",
                now=now + 1,
                outcome=dict(
                    state="waiting",
                    checkpoint_hex=None,
                    subscription="alarm",
                    deadline=now + 2,
                ),
            ),
        )
        expired = cli("wake", "engine")
        assert (
            len(expired) == 1
            and expired[0]["execution"] == timer["execution"]
            and expired[0]["status"] == "completed"
        )
        assert cli("wake", "engine") == []
        print("durable due timer consumed in a fresh worker", flush=True)
        restored = work / "restored"
        cli(
            "restore",
            restored,
            "0" * 64,
            location=snapshot,
            failure="backup digest mismatch",
        )
        assert not restored.exists()
        cli("restore", restored, backup_digest, location=snapshot)
        assert cli("wake", "engine", location=restored)[0]["execution"] == child
        assert cli("wake", "engine", location=restored)[0]["execution"] == old_id
        with sqlite3.connect(restored / "state/executions.sqlite") as db:
            db.execute("pragma user_version=99")
        cli(
            "activate",
            v1,
            location=restored,
            failure="incompatible execution-store schema",
        )
        assert (restored / "active").read_text() == v1
        print(
            "max child RSS bytes",
            resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss,
        )
        print("release, rollback, external wake and restore passed", flush=True)


if __name__ == "__main__":
    main()
