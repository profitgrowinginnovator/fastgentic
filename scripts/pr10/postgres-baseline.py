"""Service baseline. Run as the postgres OS user only in the mount-free test VM."""
import os
import json
import select
import sys
from pathlib import Path
import secrets
import signal
import subprocess
import tempfile
import time

PORT = "49370"
CERT = Path("/var/lib/postgresql/pr10-tls/server.crt")
KEY = CERT.with_suffix(".key")
CA = CERT.with_name("ca.crt")
POOL = "49371"


def sql(query, database="postgres", *, environment=None, timeout=12, success=True):
    env = dict(os.environ, PGPORT=PORT, PGCONNECT_TIMEOUT="3")
    env.update(environment or {})
    p = subprocess.run(
        ["psql", "-XAtqw", "-v", "ON_ERROR_STOP=1", "-d", database],
        input=query,
        text=True,
        capture_output=True,
        env=env,
        timeout=timeout,
    )
    if success and p.returncode:
        # A query can contain a temporary credential. Keep query text out of errors.
        raise RuntimeError("psql failed: " + str(p.returncode))
    return p


def write_pool_users(path, roles):
    entries = []
    for role in roles:
        if not role.isascii() or not role.isidentifier():
            raise ValueError("invalid fixture role")
        verifier = sql(f"SELECT rolpassword FROM pg_authid WHERE rolname='{role}'").stdout.strip()
        if not verifier.startswith("SCRAM-SHA-256$") or any(c in verifier for c in '\r\n"'):
            raise ValueError("expected the database role's SCRAM verifier")
        entries.append(f'"{role}" "{verifier}"\n')
    path.write_text("".join(entries))


def start_pool(work, database):
    auth = work / "users"
    config = work / "pool.ini"
    config.write_text(
        f"""[databases]
{database} = host=127.0.0.1 port={PORT} dbname={database}
unavailable = host=127.0.0.1 port=49999 dbname={database}
[pgbouncer]
listen_addr=127.0.0.1
listen_port={POOL}
unix_socket_dir={work}
auth_type=scram-sha-256
auth_file={auth}
client_tls_sslmode=require
client_tls_cert_file={CERT}
client_tls_key_file={KEY}
server_tls_sslmode=verify-full
server_tls_ca_file={CA}
pool_mode=transaction
default_pool_size=1
max_db_connections=1
query_wait_timeout=2
server_login_retry=1
server_connect_timeout=2
"""
    )
    with (work / "pool.log").open("w") as log:
        return subprocess.Popen(["pgbouncer", str(config)], stdout=log, stderr=log)


def run(work):
    database = "fg10_" + secrets.token_hex(5)
    roles = [database + "_a", database + "_b"]
    passwords = {r: secrets.token_hex(24) for r in roles}
    auth = work / "users"
    proc = None
    created = []
    db_created = False

    def credentials():
        write_pool_users(auth, roles)

    def env(role):
        return dict(
            PGUSER=role,
            PGPASSWORD=passwords[role],
            PGHOST="127.0.0.1",
            PGPORT=POOL,
            PGSSLMODE="verify-full",
            PGSSLROOTCERT=str(CA),
        )

    try:
        for r in roles:
            sql("CREATE ROLE " + r + " LOGIN PASSWORD '" + passwords[r] + "';")
            created.append(r)
        sql("CREATE DATABASE " + database)
        db_created = True
        sql(
            "CREATE TABLE item (tenant name NOT NULL DEFAULT current_user, value text NOT NULL);"
            "ALTER TABLE item ENABLE ROW LEVEL SECURITY;"
            "CREATE POLICY own ON item USING (tenant=current_user) WITH CHECK (tenant=current_user);"
            "GRANT SELECT,INSERT ON item TO " + ",".join(roles),
            database,
        )
        credentials()
        proc = start_pool(work, database)
        for _ in range(40):
            if proc.poll() is not None:
                raise RuntimeError("pool exited before readiness")
            if (
                sql(
                    "SELECT 1", database, environment=env(roles[0]), success=False
                ).returncode
                == 0
            ):
                break
            time.sleep(0.1)
        else:
            raise TimeoutError("pool readiness")
        for r in roles:
            sql(
                "INSERT INTO item(value) VALUES ('synthetic');",
                database,
                environment=env(r),
            )
            check = sql("SELECT tenant FROM item", database, environment=env(r))
            assert check.stdout.strip() == r
        print("verified TLS pool, SCRAM and tenant row policies", flush=True)
        r = roles[-1]
        holder = subprocess.Popen(
            ["psql", "-XAtqw", "-d", database, "-c", "SELECT pg_sleep(5.5)"],
            env={**os.environ, **env(r)},
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
        )
        try:
            for _ in range(30):
                count = sql(
                    "SELECT count(*) FROM pg_stat_activity WHERE datname='"
                    + database
                    + "' AND state='active' AND query LIKE 'SELECT pg_sleep%'"
                ).stdout.strip()
                if count == "1":
                    break
                time.sleep(0.1)
            else:
                raise TimeoutError("pool holder")
            start = time.monotonic()
            failure = sql("SELECT 1", database, environment=env(r), success=False)
            assert failure.returncode and "query_wait_timeout" in failure.stderr
            print(
                "pool exhaustion rejected in",
                round(time.monotonic() - start, 2),
                "seconds",
                flush=True,
            )
            assert holder.wait(timeout=8) == 0
        finally:
            if holder.poll() is None:
                holder.terminate()
                holder.wait(timeout=5)
        old = env(r)
        passwords[r] = secrets.token_hex(24)
        sql("ALTER ROLE " + r + " PASSWORD '" + passwords[r] + "';")
        credentials()
        proc.send_signal(signal.SIGHUP)
        time.sleep(0.5)
        assert sql("SELECT 1", database, environment=old, success=False).returncode
        assert sql("SELECT 1", database, environment=env(r)).stdout.strip() == "1"
        start = time.monotonic()
        assert sql(
            "SELECT 1", "unavailable", environment=env(r), success=False
        ).returncode
        print(
            "rotated credential accepted, old credential denied; unavailable backend rejected in",
            round(time.monotonic() - start, 2),
            "seconds",
            flush=True,
        )
    finally:
        if proc and proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=8)
        if db_created:
            sql("DROP DATABASE " + database + " WITH (FORCE)")
        for r in created:
            sql("DROP ROLE " + r)


if __name__ == "__main__":
    os.umask(0o077)
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        if sys.argv[1:] == ["--serve"]:
            # Credential input comes over the private SSH stream.
            database, password = json.loads(sys.stdin.readline())
            assert database.startswith("fgsuite_") and database.isidentifier()
            assert len(password) == 64 and all(
                c in "0123456789abcdef" for c in password
            )
            write_pool_users(work / "users", [database])
            proc = start_pool(work, database)
            try:
                for _ in range(100):
                    if proc.poll() is not None:
                        raise RuntimeError("PgBouncer startup")
                    if (work / (".s.PGSQL." + POOL)).exists():
                        break
                    time.sleep(0.1)
                else:
                    raise TimeoutError("PgBouncer startup")
                print("READY", flush=True)
                if select.select([sys.stdin], [], [], 600)[0]:
                    sys.stdin.readline()
            finally:
                proc.terminate()
                proc.wait(timeout=10)
        else:
            run(work)
