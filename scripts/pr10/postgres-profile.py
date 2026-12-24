"""Compose the SQL profile and exercise the retained invoice and PostgreSQL on the frozen host."""
import json
import os
import plistlib
import sys
import runpy
import secrets
import subprocess
import tempfile
import time
from pathlib import Path

base = runpy.run_path(str(Path(__file__).with_name("probe-egress.py")))
root, out, dev, sha, write, package = (
    base[k] for k in ("root", "out", "dev", "sha", "write", "package")
)
host = out / "binding-host"
endpoint = "127.0.0.1:49370"
lima = os.environ.get("LIMACTL", "/opt/homebrew/bin/limactl")


def write_binding_password(folder, value):
    """Project the test provider's file credential on an encrypted or memory volume."""
    status = folder.stat()
    if status.st_uid != os.getuid() or status.st_mode & 0o077:
        raise ValueError("provider fixture bindings require an owner-only directory")
    if sys.platform == "darwin":
        device = subprocess.check_output(["df", "-P", folder], text=True, timeout=10).splitlines()[-1].split()[0]
        info = plistlib.loads(subprocess.check_output(["diskutil", "info", "-plist", device], timeout=10))
        protected = info.get("EncryptionThisVolumeProper") is True
    elif sys.platform.startswith("linux"):
        filesystem = subprocess.check_output(
            ["findmnt", "--noheadings", "--output", "FSTYPE", "--target", folder],
            text=True, timeout=10,
        ).strip()
        protected = filesystem in {"tmpfs", "ramfs"}
    else:
        protected = False
    if not protected:
        raise ValueError("run the provider fixture on an encrypted macOS volume or Linux tmpfs")
    with tempfile.NamedTemporaryFile(dir=folder, delete=False) as projected:
        try:
            projected.write(value.encode())
            projected.flush()
            os.replace(projected.name, folder / "password")
        finally:
            Path(projected.name).unlink(missing_ok=True)



def candidate_host():
    binary = out / "release-candidate/fastgentic-host"
    pins = json.loads(
        (root / "docs/evidence/pr-10/qualification-binaries.json").read_bytes()
    )
    if sha(binary) != pins["fastgentic-host"]:
        raise ValueError("candidate host differs from qualification pin")
    return binary


def guest(*cmd, stdin=None):
    r = subprocess.run(
        [
            lima,
            "shell",
            "--workdir=/tmp",
            "enterprise",
            "--",
            "sudo",
            "-u",
            "postgres",
            *cmd,
        ],
        input=stdin,
        capture_output=True,
        timeout=60,
        check=False,
    )
    if r.returncode:
        raise RuntimeError(
            "isolated PostgreSQL fixture command failed: " + str(r.returncode)
        )
    return r.stdout


def admin(sql, db="postgres"):
    return guest(
        "psql",
        "-XAtqw",
        "-v",
        "ON_ERROR_STOP=1",
        "-p",
        "49370",
        "-d",
        db,
        stdin=sql.encode(),
    ).strip()


def build(*, vault=False, pg_state=False, broker=False, review=False, identity=False):
    broker = broker or review
    profile = out / ("vault-profile" if vault else "sql-profile")
    name = "postgres-vault" if vault else "postgres"
    if pg_state:
        profile, name = out / "durable-profile", "postgres-durable"
    if broker:
        profile, name = out / "broker-profile", "enterprise-broker"
    if review:
        profile, name = out / "review-profile", "enterprise-review"
    if identity:
        profile, name = out / "identity-profile", "enterprise-identity"
    profile.mkdir(exist_ok=True)
    compiler = root / "target/pr-06a-production/fastgentic-compiler"
    wt = dev / "wasm-tools-1.264.0-aarch64-macos/wasm-tools"
    assert (
        sha(compiler)
        == "8de9435ef067db096658ec8c485e9e968458020f573f7631ba1fbdf7cd628d93"
    )
    subprocess.run(
        [
            compiler,
            "embed-definition",
            root / f"examples/infrastructure/{name}.json",
            profile / "definition.wat",
        ],
        check=True,
        timeout=30,
    )
    subprocess.run(
        [wt, "parse", profile / "definition.wat", "-o", profile / "definition.wasm"],
        check=True,
        timeout=30,
    )
    catalog = root / "examples/infrastructure"
    registry = json.loads((catalog / "enterprise-registry.json").read_bytes())
    definition = json.loads((catalog / f"{name}.json").read_bytes())
    selected = {
        registry["providers"][capability][implementation]
        for capability, implementation in definition["providers"].items()
    }
    selected.update(registry["adapters"][adapter] for adapter in definition["adapters"])
    components = {
        package: root / registry["packages"][package]
        for package in sorted(selected - {"local"})
    }
    components["data"] = profile / "definition.wasm"
    components["local"] = (
        out / "sql-profile" if pg_state else profile
    ) / "local-infrastructure.wasm"
    wasm = profile / "infrastructure.wasm"
    cmd = [
        dev / "wac/bin/wac",
        "compose",
        root / f"examples/infrastructure/{name}.wac",
        "-o",
        wasm,
    ]
    for name, path in components.items():
        cmd += ["--dep", f"fastgentic:{name}={path}"]
    subprocess.run(cmd, check=True, timeout=90)
    subprocess.run([wt, "validate", "--features", "all", wasm], check=True, timeout=90)
    world = subprocess.check_output(
        [wt, "component", "wit", wasm], text=True, timeout=90
    )
    assert all(
        "@0.3." in line
        for line in world.splitlines()
        if line.strip().startswith("import wasi:")
    )
    write(
        profile / "lock.json",
        dict(composed=sha(wasm), **{k: sha(v) for k, v in components.items()}),
    )
    return wasm


def check(work, wasm, db, pw, state_role=None, state_pw=None):
    host = candidate_host() if state_role else out / "binding-host"
    if not state_role:
        assert (
            sha(host)
            == "bcd479d5cadd0743f98c3ee14b94a8d13bace325ad66352e2bad628d465f2bb3"
        )
    app = root / "target/pr-06/application/application.wasm"
    assert (
        sha(app) == "32dd12f35af12ec3d73667d99fd95628722158ebbf16e8daea9f131134fc5860"
    )
    definition = json.loads((app.parent / "definition.json").read_bytes())
    binding = work / "binding"
    binding.mkdir()
    state = work / "state"
    state.mkdir()
    (binding / "ca.der").write_bytes(
        guest(
            "openssl",
            "x509",
            "-in",
            "/var/lib/postgresql/pr10-tls/ca.crt",
            "-outform",
            "DER",
        )
    )
    write_binding_password(binding, pw)
    statements = {}
    for name in [
        "create_supplier",
        "create_invoice",
        "add_supplier",
        "save_invoice",
        "find_invoice",
    ]:
        text = (root / f"examples/invoice/statements/{name}.sql").read_text().strip()
        for i in range(text.count("?")):
            text = text.replace("?", f"${i+1}", 1)
        statements[name] = dict(
            sql=text,
            read_only=name == "find_invoice",
            columns=[["id", "text"], ["total", "integer"]]
            if name == "find_invoice"
            else [],
        )
    config = dict(
        tenant="acme",
        endpoint=endpoint,
        server_name="localhost",
        database=db,
        user=db,
        statements=statements,
    )
    write(binding / "config.json", config)
    operation = ["fs:sql", "sql:migrate:1"] + ["sql:" + k for k in statements]
    manage = ["execution-store.manage", "fs:execution-store"]
    grants = definition["capabilities"]["intake"]["permissions"]
    ids = {
        k: dict(tenant="acme", actor=k, scopes=v)
        for k, v in dict(
            operator=["invoke:sql", *operation],
            worker=["invoke:intake", *grants],
            store=["invoke:state", *manage],
        ).items()
    }
    limits = dict(fuel=600000000, deadline_ms=60000, dispatch_depth=8)
    key = work / "test.key"
    subprocess.run(
        ["openssl", "genpkey", "-algorithm", "ED25519", "-out", key],
        check=True,
        timeout=10,
    )

    def sign(component, name, routes):
        folder = work / name
        if component == wasm:
            pins = json.loads((wasm.parent / "lock.json").read_bytes())
        else:
            pins = dict(composed=sha(component))
        write(work / "pins", pins)
        write(
            work / "routes",
            dict(routes=routes, identities=ids, execution_limits=limits),
        )
        package(
            component,
            work / "pins",
            work / "routes",
            key,
            "local",
            "acme",
            4102444800000,
            folder,
        )
        cfg = json.loads((folder / "deployment.json").read_bytes())
        for route in cfg["routes"].values():
            for k in ["component", "release"]:
                route[k] = str(folder / route[k])
        return cfg

    def mount(scope, path, name, ro):
        return dict(scope=scope, path=str(path), guest_path=name, read_only=ro)

    state_route = dict(
        capability="execution-store",
        contract="local.execution-store@1",
        max_grants=manage,
        files=[mount("fs:execution-store", state, "/data", False)],
    )
    if state_role:
        assert "sqlite" not in json.loads((wasm.parent / "lock.json").read_bytes())
        (state / "ca.der").write_bytes((binding / "ca.der").read_bytes())
        write_binding_password(state, state_pw)
        write(state / "config.json", {**config, "user": state_role, "statements": {}})
        state_route.update(
            max_grants=manage + ["tcp:connect:" + endpoint],
            files=[mount("fs:execution-store", state, "/binding", True)],
            provider_transport=dict(endpoint=endpoint, required_scopes=manage),
        )
    infra = sign(
        wasm,
        "infrastructure",
        dict(
            sql=dict(
                capability="sql",
                contract="local.sql@1",
                max_grants=operation + ["tcp:connect:" + endpoint],
                files=[mount("fs:sql", binding, "/binding", True)],
                provider_transport=dict(endpoint=endpoint, required_scopes=["fs:sql"]),
            ),
            state=state_route,
        ),
    )
    apps = sign(
        app,
        "application",
        {
            k: dict(
                capability=k, contract=f"invoice.{k}@1", max_grants=v["permissions"]
            )
            for k, v in definition["capabilities"].items()
        },
    )
    for r in apps["routes"].values():
        r["infrastructure"] = False
    direct = work / "direct.json"
    write(direct, infra)
    durable = work / "durable.json"
    write(
        durable,
        {
            **infra,
            "routes": {**infra["routes"], **apps["routes"]},
            "execution_store": dict(
                route="state",
                contract="local.execution-store@1",
                identity="store",
                policy_ref="local",
            ),
        },
    )

    def call(*args, error=None):
        start = time.monotonic()
        p = subprocess.run(
            [host, *args],
            capture_output=True,
            text=True,
            timeout=120,
            env={**os.environ, "RAYON_NUM_THREADS": "4"},
        )
        print(
            args[0],
            args[2],
            round(time.monotonic() - start, 2),
            p.returncode,
            p.stdout.strip(),
            p.stderr.strip() if p.returncode else "",
            flush=True,
        )
        if error:
            assert (
                p.returncode == 1
                and json.loads(p.stderr.splitlines()[-1])["code"] == error
            ), p.stderr
            return
        assert p.returncode == 0, p.stderr
        return json.loads(p.stdout)

    def sql(payload, error=None):
        write(work / "request", payload)
        return call(
            "run",
            direct,
            "operator",
            "sql",
            "local.sql@1",
            work / "request",
            error=error,
        )

    migration = dict(
        schema_version=0,
        migrate_to=1,
        statements=[
            dict(statement=k, parameters=[], read_only=False)
            for k in ["create_supplier", "create_invoice"]
        ],
    )
    assert sql(migration) == dict(version=1, replayed=False)
    assert sql(migration) == dict(version=1, replayed=True)
    sql(
        {**migration, "statements": list(reversed(migration["statements"]))},
        "incompatible",
    )
    add = dict(statement="add_supplier", parameters=["synthetic"], read_only=False)
    sql(dict(schema_version=2, statements=[add]), "incompatible")
    sql(dict(schema_version=1, statements=[add, add]), "conflict")
    sql({**add, "read_only": True}, "incompatible")
    sql(add)
    assert admin("SELECT count(*) FROM supplier", db) == b"1"
    rotated = secrets.token_hex(24)
    admin(f"ALTER ROLE {db} PASSWORD '{rotated}';")
    sql(dict(statement="find_invoice", parameters=["inv-1"]), "denied")
    write_binding_password(binding, rotated)
    write(
        work / "request",
        dict(id="inv-1", supplier="synthetic", lines=[7, 9, 5], approved=True),
    )
    run = call("run", durable, "worker", "intake", "invoice.intake@1", work / "request")
    if state_role:
        # A different persistent schema must block admission before a claim.
        admin(
            "UPDATE fastgentic_state.tenants SET schema_version=2 WHERE tenant='acme'",
            db,
        )
        try:
            incompatible = subprocess.run(
                [host, "resume", durable, "worker", run["execution"]],
                capture_output=True,
                text=True,
                timeout=90,
                env={**os.environ, "RAYON_NUM_THREADS": "4"},
            )
            assert (
                incompatible.returncode == 1 and "Incompatible" in incompatible.stderr
            ), incompatible.stderr
            assert admin("SELECT revision FROM fastgentic_state.executions", db) == b"2"
            print(
                "incompatible schema rejected before claim; revision remained 2",
                flush=True,
            )
        finally:
            admin(
                "UPDATE fastgentic_state.tenants SET schema_version=1 WHERE tenant='acme'",
                db,
            )
        assert run["status"] == "runnable"
        assert (
            admin(
                "SELECT count(*) FROM fastgentic_state.executions WHERE record::jsonb->>'checkpoint_hex' IS NOT NULL",
                db,
            )
            == b"1"
        )
        guest("pg_ctlcluster", "17", "main", "stop")
        try:
            stopped = subprocess.run(
                [host, "resume", durable, "worker", run["execution"]],
                capture_output=True,
                text=True,
                timeout=120,
            )
            assert (
                stopped.returncode == 1
                and "store activation failed Unavailable" in stopped.stderr
            ), stopped.stderr
        finally:
            guest("pg_ctlcluster", "17", "main", "start")
        print(
            "checkpoint independently inspected; database outage denied activation; restarted cluster",
            flush=True,
        )
    for _ in range(8):
        if run["status"] == "completed":
            break
        assert run["status"] == "runnable", run
        run = call("resume", durable, "worker", run["execution"])
    assert run["status"] == "completed" and json.loads(run["output_json"]) == {
        "id": "inv-1",
        "total": 21,
    }
    assert admin("SELECT id,total FROM invoice", db) == b"inv-1|21"
    if state_role:
        for table, col, expected_rows in [
            ("executions", "record::jsonb->>'status'", b"completed|1"),
            (
                "outbox",
                "payload::jsonb->>'kind'",
                b"claimed|4\ncreated|1\ntransition|4",
            ),
            ("effects", "state", b"receipt|3"),
        ]:
            rows = admin(
                f"SELECT {col},count(*) FROM fastgentic_state.{table} GROUP BY 1 ORDER BY 1",
                db,
            )
            print(table, rows.decode(), flush=True)
            assert rows == expected_rows, (table, rows)
        assert not list(work.rglob("*.sqlite"))
    print(
        "persisted invoice inv-1 total 21; host",
        sha(host),
        "invoice",
        sha(app),
        "infrastructure",
        sha(Path(infra["routes"]["sql"]["component"])),
        flush=True,
    )


if __name__ == "__main__":
    os.umask(0o077)
    import argparse

    parser = argparse.ArgumentParser()
    parser.add_argument("--pg-state", action="store_true")
    pg_state = parser.parse_args().pg_state
    wasm = build(pg_state=pg_state)
    db = "fg10_" + secrets.token_hex(8)
    pw = secrets.token_hex(32)
    state_role = "state_" + secrets.token_hex(8) if pg_state else None
    state_pw = secrets.token_hex(32)
    admin(f"CREATE ROLE {db} LOGIN PASSWORD '{pw}';")
    try:
        admin(f"CREATE DATABASE {db} OWNER {db}")
        try:
            admin(
                f"SET ROLE {db}; CREATE TABLE fastgentic_schema(singleton boolean PRIMARY KEY CHECK(singleton),version integer NOT NULL,digest text NOT NULL); INSERT INTO fastgentic_schema VALUES(true,0,'')",
                db,
            )
            if pg_state:
                admin(f"CREATE ROLE {state_role} LOGIN PASSWORD '{state_pw}'")
                migration = (
                    root / "components/providers/postgres/state-v1.sql"
                ).read_text()
                # Force failure after the last DDL statement but before commit,
                # then verify the migration can be retried on the same database.
                try:
                    admin(migration.replace("COMMIT;", "SELECT 1/0; COMMIT;"), db)
                except RuntimeError:
                    pass
                else:
                    raise AssertionError(
                        "faulted state migration unexpectedly committed"
                    )
                assert (
                    admin("SELECT to_regnamespace('fastgentic_state') IS NULL", db)
                    == b"t"
                )
                admin(migration, db)
                assert (
                    admin(
                        "SELECT count(*) FROM pg_tables WHERE schemaname='fastgentic_state'",
                        db,
                    )
                    == b"6"
                )
                print(
                    "state schema 0 to 1: fault rolled back all DDL; retry installed six tables",
                    flush=True,
                )
                admin(
                    f"INSERT INTO fastgentic_state.tenants VALUES('acme',1); GRANT USAGE ON SCHEMA fastgentic_state TO {state_role}; GRANT SELECT,INSERT,UPDATE,DELETE ON ALL TABLES IN SCHEMA fastgentic_state TO {state_role}; GRANT USAGE ON ALL SEQUENCES IN SCHEMA fastgentic_state TO {state_role}",
                    db,
                )
            with tempfile.TemporaryDirectory(dir=out) as temp:
                check(Path(temp), wasm, db, pw, state_role, state_pw)
        finally:
            admin(f"DROP DATABASE {db} WITH (FORCE)")
    finally:
        admin(f"DROP ROLE {db}")
        if state_role:
            admin(f"DROP ROLE IF EXISTS {state_role}")
