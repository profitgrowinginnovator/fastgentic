"""Check real at-least-once delivery and content-addressed objects across a broker restart."""
import hashlib
import json
import os
from pathlib import Path
import secrets
import socket
import subprocess
import tempfile
import time


def check(work, application=None):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    ca = work / "server.crt"
    key = work / "server.key"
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
            "subjectAltName=DNS:localhost,IP:127.0.0.1",
            "-addext",
            "basicConstraints=critical,CA:FALSE",
            "-addext",
            "extendedKeyUsage=serverAuth",
            "-keyout",
            key,
            "-out",
            ca,
        ],
        check=True,
        timeout=15,
        stderr=subprocess.DEVNULL,
    )
    users = {name: secrets.token_hex(24) for name in ["acme", "other"]}
    config = work / "server.conf"
    config.write_text(
        json.dumps(
            dict(
                host="127.0.0.1",
                port=port,
                tls=dict(cert_file=str(ca), key_file=str(key)),
                jetstream=dict(
                    store_dir=str(work / "store"), max_file_store=64 * 1024 * 1024
                ),
                accounts={
                    k: dict(jetstream="enabled", users=[dict(user=k, password=v)])
                    for k, v in users.items()
                },
            )
        )
    )

    def cli(*args, user="acme", password=None, check=True):
        env = {k: v for k, v in os.environ.items() if not k.startswith("NATS_")}
        env.update(
            NATS_URL=f"tls://127.0.0.1:{port}",
            NATS_USER=user,
            NATS_PASSWORD=password or users[user],
            NATS_CA=str(ca),
            NATS_TIMEOUT="2s",
        )
        r = subprocess.run(
            ["nats", "--no-context", *args],
            env=env,
            capture_output=True,
            text=True,
            stdin=subprocess.DEVNULL,
            timeout=8,
        )
        if check and r.returncode:
            raise RuntimeError(f"NATS {args[:2]}: {r.stderr}")
        return r

    def start():
        p = subprocess.Popen(
            ["nats-server", "-c", config],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            for _ in range(40):
                if p.poll() is not None:
                    raise RuntimeError(
                        f"NATS server exited at startup ({p.returncode})"
                    )
                if cli("stream", "ls", "--json", check=False).returncode == 0:
                    return p
                time.sleep(0.1)
            raise TimeoutError("NATS readiness")
        except BaseException:
            stop(p)
            raise

    def stop(p):
        if p.poll() is None:
            p.terminate()
            try:
                p.wait(timeout=8)
            except subprocess.TimeoutExpired:
                p.kill()
                p.wait(timeout=3)

    for cmd in (["nats", "--version"], ["nats-server", "--version"]):
        print(subprocess.check_output(cmd, text=True, timeout=30).strip(), flush=True)
    proc = start()
    try:
        cli(
            "stream",
            "add",
            "WORK",
            "--subjects=tasks",
            "--storage=file",
            "--retention=limits",
            "--defaults",
        )
        cli(
            "consumer",
            "add",
            "WORK",
            "WORKERS",
            "--ack=explicit",
            "--wait=1s",
            "--pull",
            "--defaults",
        )
        for _ in range(2):
            cli("pub", "tasks", "payload", "-H", "Nats-Msg-Id:synthetic")
        stats = json.loads(cli("stream", "info", "WORK", "--json").stdout)
        assert stats["state"]["messages"] == 1
        msg = cli("consumer", "next", "WORK", "WORKERS", "--no-ack", "--raw")
        assert msg.stdout.strip() == "payload", msg.stdout
        data = b"\x00synthetic archived artifact\xff"
        digest = hashlib.sha256(data).hexdigest()
        (work / "source").write_bytes(data)
        cli("object", "add", "ARTIFACTS", "--storage=file", "--max-bucket-size=4MiB")
        cli(
            "object",
            "put",
            "ARTIFACTS",
            str(work / "source"),
            "--name=" + digest,
            "--no-progress",
            "--force",
        )
        if application:
            cli(
                "stream",
                "add",
                "FGWORK",
                "--subjects=work.*,done.*",
                "--storage=file",
                "--retention=limits",
                "--defaults",
            )
            application(f"127.0.0.1:{port}", ca, users["acme"], cli)
        stop(proc)
        proc = start()
        assert (
            cli(
                "consumer", "next", "WORK", "WORKERS", "--ack", "--raw", "--wait=2s"
            ).stdout.strip()
            == "payload"
        )
        stats = json.loads(cli("consumer", "info", "WORK", "WORKERS", "--json").stdout)
        assert stats["num_ack_pending"] == 0 and stats["num_pending"] == 0, stats
        cli(
            "object",
            "get",
            "ARTIFACTS",
            digest,
            "-O",
            str(work / "read"),
            "--no-progress",
            "--force",
        )
        assert (work / "read").read_bytes() == data
        for lookup in [
            ("stream", "info", "WORK"),
            ("object", "info", "ARTIFACTS", digest),
        ]:
            assert cli(*lookup, user="other", check=False).returncode != 0
        assert (
            cli("stream", "ls", "--json", password="invalid", check=False).returncode
            != 0
        )
        print(
            "duplicate publish stored once; outstanding delivery redelivered and acknowledged after restart; binary object survived restart; second account and bad credential denied",
            flush=True,
        )
    finally:
        stop(proc)


if __name__ == "__main__":
    os.umask(0o077)
    with tempfile.TemporaryDirectory() as tmp:
        check(Path(tmp))
