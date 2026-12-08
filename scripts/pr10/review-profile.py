"""Exercise the retained signed human application with TLS model inference and PostgreSQL history."""
import importlib.util
import json
import json
import os
from pathlib import Path
import runpy
import secrets
import socket
import ssl
import subprocess
import sys
import time
import urllib.error
import urllib.request

suite = runpy.run_path(str(Path(__file__).with_name("store-conformance.py")))
pg = suite["pg"]
out, root, write = (pg[k] for k in ("out", "root", "write"))
sys.path.insert(0, str(root / "scripts/pr09"))
from with_model import main as with_model
from durable_review import exercise


def endpoint():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return f"127.0.0.1:{sock.getsockname()[1]}"


def qualify(work, wasm, backend):
    addr = endpoint()
    model = work / "model-binding"
    model.mkdir()
    key = work / "server.key"
    cert = work / "server.crt"
    subprocess.run(
        [
            "openssl",
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-days",
            "1",
            "-subj",
            "/CN=localhost",
            "-addext",
            "subjectAltName=DNS:localhost",
            "-addext",
            "basicConstraints=critical,CA:FALSE",
            "-keyout",
            key,
            "-out",
            cert,
        ],
        check=True,
        timeout=10,
        stderr=subprocess.DEVNULL,
    )
    token = secrets.token_hex(32)
    (model / "ca.der").write_bytes(ssl.PEM_cert_to_DER_cert(cert.read_text()))
    (model / "token").write_text(token)
    write(
        model / "config.json",
        dict(
            tenant="acme",
            model="gemma3:latest",
            digest="a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a",
            endpoint=addr,
            server_name="localhost",
        ),
    )
    # Caddy and Ollama run locally. Only the two inference API paths pass the bearer check.
    config = work / "Caddyfile"
    port = addr.split(":")[1]
    config.write_text(
        f"""{{ 
    admin off
    auto_https off
    persist_config off
}}
https://:{port} {{
    bind 127.0.0.1
    tls {cert} {key}
    @allowed {{
        header Authorization "Bearer {token}"
        path /api/tags /api/generate
    }}
    handle @allowed {{
        reverse_proxy {backend} {{
            header_up -Authorization
            header_up Host {backend}
        }}
    }}
    respond 403
}}
"""
    )
    with (work / "proxy.log").open("w") as log:
        service = subprocess.Popen(
            ["caddy", "run", "--config", config, "--adapter", "caddyfile"],
            env={
                **os.environ,
                "XDG_DATA_HOME": str(work),
                "XDG_CONFIG_HOME": str(work),
            },
            stdout=log,
            stderr=log,
        )
        try:
            for _ in range(80):
                if service.poll() is not None:
                    raise RuntimeError("TLS proxy failed to start")
                try:
                    with urllib.request.urlopen(
                        f"https://localhost:{port}/api/tags",
                        context=ssl.create_default_context(cafile=str(cert)),
                        timeout=1,
                    ):
                        pass
                except urllib.error.HTTPError as err:
                    assert err.code == 403
                    break
                except OSError:
                    time.sleep(0.1)
            else:
                raise TimeoutError("model TLS readiness")
            print("TLS model proxy denied anonymous request", flush=True)
            # Model provisioning is separate from the bounded business invocation.
            warm = urllib.request.Request(
                f"https://localhost:{port}/api/generate",
                headers={
                    "Authorization": "Bearer " + token,
                    "Content-Type": "application/json",
                },
                data=json.dumps(
                    {"model": "gemma3:latest", "stream": False, "keep_alive": "1h"}
                ).encode(),
            )
            start = time.monotonic()
            with urllib.request.urlopen(
                warm, context=ssl.create_default_context(cafile=str(cert)), timeout=300
            ) as response:
                loaded = json.loads(response.read(65536))
            assert loaded["done"] and loaded["done_reason"] == "load", loaded
            print(
                "model ready over authenticated TLS in seconds",
                round(time.monotonic() - start, 2),
                flush=True,
            )
            with suite["fixture"](work / "state") as db:

                def rows(column, table):
                    raw = pg["admin"](
                        f"SELECT {column} FROM fastgentic_state.{table} WHERE tenant='acme' ORDER BY rowid",
                        db,
                    )
                    return [json.loads(line) for line in raw.splitlines()]

                exercise(
                    work,
                    dict(
                        wasm=wasm,
                        model=model,
                        endpoint=addr,
                        pg_endpoint=pg["endpoint"],
                        host=pg["candidate_host"](),
                        records=lambda: rows("record", "executions"),
                        events=lambda: rows("payload", "outbox"),
                    ),
                )
                print(
                    "PostgreSQL effect journal",
                    pg["admin"](
                        "SELECT state,count(*) FROM fastgentic_state.effects GROUP BY state",
                        db,
                    ).decode(),
                    flush=True,
                )
        finally:
            service.terminate()
            try:
                service.wait(timeout=10)
            except subprocess.TimeoutExpired:
                service.kill()
                service.wait(timeout=5)


if __name__ == "__main__":
    if importlib.util.find_spec("playwright") is None:
        python = root / "target/pr-08/venv/bin/python"
        if not python.is_file() or Path(sys.prefix) == python.parent.parent:
            raise RuntimeError(
                "install the pinned scripts/pr08/requirements.txt in target/pr-08/venv"
            )
        os.execv(str(python), [str(python), "-u", __file__])
    os.umask(0o077)
    wasm = pg["build"](review=True)
    os.environ["FASTGENTIC_CRASH_HOST"] = str(out / "review-crash/fastgentic-host")
    backend = endpoint()
    with_model(
        lambda work: qualify(work, wasm, backend),
        address=backend,
        startup_seconds=120,
        keep_alive="1h",
    )
