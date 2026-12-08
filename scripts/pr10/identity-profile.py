"""Verify a subject-bound, revocable OIDC session at signed application ingress."""
import base64
import json
import os
from pathlib import Path
import runpy
import secrets
import ssl
import subprocess
import tempfile
import time

base = runpy.run_path(str(Path(__file__).with_name("broker-profile.py")))
pg, sign = base["pg"], base["sign"]
out, write, sha = pg["out"], pg["write"], pg["sha"]
vault = runpy.run_path(str(Path(__file__).with_name("vault-transit.py")))


def qualify(work, wasm, address, ca, api, root, on_signed_profile=None):
    app = pg["root"] / "target/pr-09/child-fixture.wasm"
    host = pg["candidate_host"]()
    issuer = "https://" + address
    api("identity/oidc/config", root, {"issuer": issuer})
    api(
        "identity/oidc/key/fastgentic",
        root,
        {"allowed_client_ids": "*", "algorithm": "EdDSA"},
    )
    permitted = [
        "invoke:app",
        "invoke:identity",
        "identity:validate",
        "identity:delegate",
        "case:read",
        "delegate:app",
    ]
    ceiling = [*permitted, "case:admin"]
    api(
        "identity/oidc/role/fastgentic",
        root,
        dict(
            key="fastgentic",
            ttl="1h",
            template=json.dumps(
                dict(tenant="acme", actor="reviewer", grants=permitted)
            ),
        ),
    )
    api("sys/auth/userpass", root, {"type": "userpass"})
    password = secrets.token_urlsafe(32)
    api(
        "sys/policies/acl/session",
        root,
        {
            "policy": 'path "identity/oidc/token/fastgentic" { capabilities = ["read"] }\npath "identity/oidc/introspect" { capabilities = ["update"] }'
        },
    )
    api(
        "auth/userpass/users/reviewer",
        root,
        dict(password=password, token_policies="session", token_ttl="1h"),
    )
    auth = api("auth/userpass/login/reviewer", "", dict(password=password))["auth"]
    session = auth["client_token"]

    def issue():
        return api("identity/oidc/token/fastgentic", session)["data"]["token"]

    token = issue()
    claims = json.loads(base64.urlsafe_b64decode(token.split(".")[1] + "=="))
    folder = work / "binding"
    folder.mkdir()
    (folder / "session").write_text(session)
    (folder / "id-token").write_text(token)
    (folder / "ca.der").write_bytes(ssl.PEM_cert_to_DER_cert(ca.read_text()))
    cfg = dict(
        tenant="acme",
        actor="reviewer",
        subject=auth["entity_id"],
        audience=api("identity/oidc/role/fastgentic", root)["data"]["client_id"],
        issuer=issuer + "/v1/identity/oidc",
        endpoint=address,
        server_name="localhost",
        max_grants=ceiling,
    )
    assert claims["iss"] == cfg["issuer"] and claims["sub"] == cfg["subject"]
    write(folder / "config.json", cfg)
    identity = dict(
        tenant="acme",
        actor="reviewer",
        scopes=ceiling,
        authorization=dict(route="identity", contract="local.identity@1"),
    )
    ids = dict(reviewer=identity)
    key = work / "sign.key"
    subprocess.run(
        ["openssl", "genpkey", "-algorithm", "ED25519", "-out", key],
        check=True,
        timeout=10,
    )
    route = dict(
        capability="identity",
        contract="local.identity@1",
        max_grants=[*ceiling, "tcp:connect:" + address],
        files=[
            dict(
                scope="identity:validate",
                path=str(folder),
                guest_path="/binding",
                read_only=True,
            )
        ],
        provider_transport=dict(
            endpoint=address, required_scopes=["identity:validate"]
        ),
    )
    infra = sign(
        work,
        key,
        ids,
        "infrastructure",
        wasm,
        dict(identity=route),
        json.loads((wasm.parent / "lock.json").read_bytes()),
    )
    apps = sign(
        work,
        key,
        ids,
        "application",
        app,
        dict(app=dict(capability="app", contract="test.flow@1", max_grants=ceiling)),
        dict(composed=sha(app)),
    )
    apps["routes"]["app"]["infrastructure"] = False
    infra["routes"].update(apps["routes"])
    write(work / "deployment", infra)

    if on_signed_profile is not None:
        return on_signed_profile(infra, folder, token, issue, permitted, api, root)

    def call(route, body, error=None):
        write(work / "request", body)
        result = subprocess.run(
            [
                host,
                "run",
                work / "deployment",
                "reviewer",
                route,
                "test.flow@1" if route == "app" else "local.identity@1",
                work / "request",
            ],
            capture_output=True,
            text=True,
            timeout=120,
            env={**os.environ, "RAYON_NUM_THREADS": "4"},
        )
        if error:
            assert result.returncode == 1 and error in result.stderr, (
                result.returncode,
                result.stderr,
                result.stdout,
            )
            return
        assert result.returncode == 0, result.stderr
        return json.loads(result.stdout)

    assert call("app", {"case": "read"}) == {"case": "read"}
    attenuated = call("identity", dict(op="delegate", scopes=["case:read"]))
    assert attenuated["scopes"] == ["case:read"]
    call(
        "identity", dict(op="delegate", scopes=["case:admin"]), error='"code":"denied"'
    )
    print(
        "signed application admitted; delegation attenuated; undelegated grant denied",
        flush=True,
    )
    for field, bad in [
        ("audience", "another-application"),
        ("tenant", "other"),
        ("subject", "unrelated-subject"),
    ]:
        write(folder / "config.json", {**cfg, field: bad})
        call("app", {}, error="identity verification denied")
        print(field, "mismatch denied", flush=True)
    write(folder / "config.json", cfg)
    api(
        "identity/oidc/role/fastgentic",
        root,
        dict(
            key="fastgentic",
            ttl="1h",
            template=json.dumps(
                dict(tenant="other", actor="reviewer", grants=permitted)
            ),
        ),
    )
    (folder / "id-token").write_text(issue())
    call("app", {}, error="identity verification denied")
    print("valid same-audience token with foreign signed tenant denied", flush=True)
    api(
        "identity/oidc/role/fastgentic",
        root,
        dict(
            key="fastgentic",
            ttl="2s",
            template=json.dumps(
                dict(tenant="acme", actor="reviewer", grants=permitted)
            ),
        ),
    )
    (folder / "id-token").write_text(issue())
    time.sleep(2.1)
    call("app", {}, error="identity verification denied")
    (folder / "id-token").write_text(token)
    with base["suite"]["fixture"](work / "state") as db:
        manage = ["fs:execution-store", "execution-store.manage"]
        state_route = dict(
            capability="execution-store",
            contract="local.execution-store@1",
            max_grants=[*manage, "tcp:connect:" + pg["endpoint"]],
            files=[
                dict(
                    scope=manage[0],
                    path=str(work / "state"),
                    guest_path="/binding",
                    read_only=True,
                )
            ],
            provider_transport=dict(endpoint=pg["endpoint"], required_scopes=manage),
        )
        store = sign(
            work,
            key,
            ids,
            "store",
            wasm,
            dict(state=state_route),
            json.loads((wasm.parent / "lock.json").read_bytes()),
        )
        infra["routes"].update(store["routes"])
        infra["identities"]["store"] = dict(
            actor="store", tenant="acme", scopes=["invoke:state", *manage]
        )
        infra["execution_store"] = dict(
            route="state",
            identity="store",
            contract="local.execution-store@1",
            policy_ref="local",
        )
        write(work / "deployment", infra)
        parent = call("app", dict(test="spawn", grants=["case:read"]))
        assert parent["status"] == "waiting", parent
        child = parent["subscription"].removeprefix("child:")
        cmd = [host, "resume", work / "deployment", "reviewer", child]
        env = {**os.environ, "RAYON_NUM_THREADS": "4"}
        resumed = subprocess.run(
            cmd, check=True, capture_output=True, text=True, timeout=180, env=env
        )
        assert set(json.loads(json.loads(resumed.stdout)["output_json"])) == {
            "invoke:app",
            "case:read",
        }
        # A live caller cannot widen a child's grants beyond the verified ID token.
        blocked = call("app", dict(test="spawn", grants=["case:admin"]))
        assert blocked["failure"] == "denied", blocked
        count = pg["admin"](
            "SELECT count(*) FROM fastgentic_state.executions WHERE parent IS NOT NULL",
            db,
        )
        assert count == b"1", count
        api("auth/token/revoke", root, dict(token=session))
        denied = subprocess.run(
            [*cmd[:-1], parent["execution"]],
            capture_output=True,
            text=True,
            timeout=180,
            env=env,
        )
        assert (
            denied.returncode == 1 and "identity verification denied" in denied.stderr
        )
        print(
            "durable delegated child ran with exactly two scopes; prohibited spawn created no child; revoked parent resume denied",
            flush=True,
        )
    infra.pop("execution_store")
    infra["routes"].pop("state")
    write(work / "deployment", infra)
    call("app", {}, error="identity verification denied")
    print(
        "expired ID token and revoked session denied; host",
        sha(host),
        "infra",
        sha(wasm),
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
        else pg["build"](identity=True)
    )
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        work = Path(tmp)
        vault["check"](work, oidc=lambda *args: qualify(work, wasm, *args))
