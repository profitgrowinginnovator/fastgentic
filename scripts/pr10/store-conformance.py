"""Run the retained execution-store suite against independent PostgreSQL databases."""
import contextlib
import os
from pathlib import Path
import runpy
import secrets
import shutil
import subprocess
import tempfile

pg = runpy.run_path(str(Path(__file__).with_name("postgres-profile.py")))
root, out, admin, guest, write = (
    pg[k] for k in ("root", "out", "admin", "guest", "write")
)


@contextlib.contextmanager
def fixture(folder):
    db = "fgsuite_" + secrets.token_hex(8)
    password = secrets.token_hex(32)
    admin(f"CREATE ROLE {db} LOGIN PASSWORD '{password}'")
    try:
        admin(f"CREATE DATABASE {db}")
        try:
            admin((root / "components/providers/postgres/state-v1.sql").read_text(), db)
            admin(
                f"INSERT INTO fastgentic_state.tenants VALUES('acme',1); GRANT USAGE ON SCHEMA fastgentic_state TO {db}; GRANT SELECT,UPDATE,INSERT,DELETE ON ALL TABLES IN SCHEMA fastgentic_state TO {db}; GRANT USAGE ON ALL SEQUENCES IN SCHEMA fastgentic_state TO {db}",
                db,
            )
            folder.mkdir()
            pg["write_binding_password"](folder, password)
            (folder / "ca.der").write_bytes(
                guest(
                    "openssl",
                    "x509",
                    "-in",
                    "/var/lib/postgresql/pr10-tls/ca.crt",
                    "-outform",
                    "DER",
                )
            )
            write(
                folder / "config.json",
                dict(
                    tenant="acme",
                    user=db,
                    database=db,
                    endpoint=pg["endpoint"],
                    server_name="localhost",
                    statements={},
                ),
            )
            yield db
        finally:
            admin(f"DROP DATABASE {db} WITH (FORCE)")
    finally:
        admin(f"DROP ROLE {db}")


if __name__ == "__main__":
    os.umask(0o077)
    with tempfile.TemporaryDirectory(dir=out) as temp, contextlib.ExitStack() as stack:
        dbs = [
            stack.enter_context(fixture(Path(temp) / name))
            for name in ["state-contract", "version-resume", "delegation"]
        ]
        shutil.copytree(Path(temp) / "state-contract", Path(temp) / "second-client")
        subprocess.run(
            [
                "python3",
                "scripts/cargo-v4.py",
                "test",
                "--release",
                "-p",
                "fastgentic-kernel",
                "--test",
                "execution_store",
                "--locked",
                "--offline",
                "--",
                "--test-threads=1",
            ],
            env={
                **os.environ,
                "RAYON_NUM_THREADS": "4",
                "FASTGENTIC_TEST_PG_BINDINGS": temp,
            },
            check=True,
            timeout=1500,
            cwd=root,
        )
        for db in dbs:
            counts = admin(
                "SELECT count(*),max(revision) FROM fastgentic_state.executions", db
            )
            assert int(counts.split(b"|")[0]) > 0
            print(
                "PostgreSQL execution count and highest revision",
                counts.decode(),
                flush=True,
            )
