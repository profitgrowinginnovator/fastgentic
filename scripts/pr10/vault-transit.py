"""Exercise Vault Transit Ed25519 with a short-lived tenant/key-scoped identity."""
import base64
import json
import os
from pathlib import Path
import secrets
import shutil
import socket
import ssl
import subprocess
import tempfile
import time
import urllib.error
import urllib.request


def check(work, bind_client=None, oidc=None, *, ttl_seconds=300):
    binary = shutil.which("vault")
    print(
        subprocess.check_output([binary, "version"], timeout=60, text=True).strip(),
        flush=True,
    )
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    address = f"127.0.0.1:{port}"
    root_token = secrets.token_hex(32)
    process = subprocess.Popen(
        [
            binary,
            "server",
            "-dev",
            "-dev-tls",
            "-dev-no-store-token",
            f"-dev-listen-address={address}",
            f"-dev-tls-cert-dir={work}",
        ],
        env={**os.environ, "VAULT_DEV_ROOT_TOKEN_ID": root_token},
        cwd=work,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    try:
        ca = work / "vault-ca.pem"
        startup_deadline = time.monotonic() + 120
        while time.monotonic() < startup_deadline:
            if process.poll() is not None:
                raise RuntimeError(
                    f"Vault exited before readiness ({process.returncode})"
                )
            if ca.is_file():
                try:
                    tls = ssl.create_default_context(cafile=str(ca))
                    with urllib.request.urlopen(
                        f"https://{address}/v1/sys/health", context=tls, timeout=1
                    ) as reply:
                        if reply.status == 200:
                            break
                except (OSError, ValueError):
                    pass
            time.sleep(0.1)
        else:
            raise TimeoutError("Vault TLS readiness")

        def request(path, token, data=None, denied=False):
            req = urllib.request.Request(
                f"https://{address}/v1/{path}",
                data=None if data is None else json.dumps(data).encode(),
                headers={"X-Vault-Token": token, "Content-Type": "application/json"},
            )
            try:
                with urllib.request.urlopen(req, context=tls, timeout=30) as reply:
                    value = json.loads(reply.read(65536) or b"{}")
            except urllib.error.HTTPError as error:
                if denied and error.code == 403:
                    return None
                raise RuntimeError(
                    f"{req.get_method()} {path}: HTTP {error.code}"
                ) from None
            if denied:
                raise AssertionError(f"unexpected authority for {path}")
            return value

        if oidc:
            oidc(address, ca, request, root_token)
            return
        request("sys/mounts/transit", root_token, {"type": "transit"})
        for name in ("acme", "other"):
            request("transit/keys/" + name, root_token, {"type": "ed25519"})
        rules = 'path "transit/keys/acme" { capabilities = ["read"] }\npath "transit/sign/acme" { capabilities = ["update"] }'
        request("sys/policies/acl/acme-sign", root_token, {"policy": rules})
        token = request(
            "auth/token/create",
            root_token,
            {
                "policies": ["acme-sign"],
                "no_default_policy": True,
                "ttl": f"{ttl_seconds}s",
                "renewable": False,
            },
        )["auth"]
        assert 0 < token["lease_duration"] <= ttl_seconds and not token["renewable"]
        identity = token["client_token"]
        payload = b"synthetic PR-10 signing fixture"

        client = bind_client(address, ca, identity) if bind_client else None

        def sign(version):
            public = request("transit/keys/acme", identity)["data"]
            assert public["latest_version"] == version and not public["exportable"]
            key = base64.b64decode(
                public["keys"][str(version)]["public_key"], validate=True
            )
            encoded = request(
                "transit/sign/acme",
                identity,
                {"input": base64.b64encode(payload).decode()},
            )["data"]["signature"]
            tag, v, sig = encoded.split(":")
            assert (tag, v, len(key)) == ("vault", f"v{version}", 32)
            (work / "pub.der").write_bytes(
                bytes.fromhex("302a300506032b6570032100") + key
            )
            (work / "signature").write_bytes(base64.b64decode(sig, validate=True))
            (work / "input").write_bytes(payload)
            subprocess.run(
                [
                    "openssl",
                    "pkeyutl",
                    "-verify",
                    "-pubin",
                    "-inkey",
                    work / "pub.der",
                    "-keyform",
                    "DER",
                    "-rawin",
                    "-in",
                    work / "input",
                    "-sigfile",
                    work / "signature",
                ],
                timeout=30,
                check=True,
                stdout=subprocess.DEVNULL,
            )
            if client:
                configure, invoke = client
                configure(version)
                resolved = invoke(dict(op="resolve", name="invoice"))
                assert resolved == dict(handle="invoice", public_key=key.hex())
                signed = invoke(dict(op="sign", name="invoice", data_hex=payload.hex()))
                assert signed == dict(signature=(work / "signature").read_bytes().hex())
                print(
                    "signed WASM matched independently verified Ed25519 version",
                    version,
                    flush=True,
                )
            return key

        old = sign(1)
        request("transit/sign/other", identity, {"input": "YQ=="}, denied=True)
        request("transit/keys/acme/rotate", identity, {}, denied=True)
        request("transit/keys/acme/rotate", root_token, {})
        assert sign(2) != old
        request("auth/token/revoke", root_token, {"token": identity})
        request("transit/keys/acme", identity, denied=True)
        if client:
            invoke = client[1]
            invoke(dict(op="resolve", name="other"), "denied")
            invoke(dict(op="resolve", name="invoice"), "denied")
        print(
            "TLS verified; independently verified Ed25519 v1/v2; cross-key signing and rotation denied; revoked identity denied",
            flush=True,
        )
    finally:
        process.terminate()
        try:
            process.wait(timeout=8)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(timeout=5)


if __name__ == "__main__":
    os.umask(0o077)
    with tempfile.TemporaryDirectory() as tmp:
        check(Path(tmp))
