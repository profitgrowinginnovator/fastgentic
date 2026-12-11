"""Build the production context locally and invoke it against a private TLS PostgreSQL database."""
import copy
import hashlib
import json
import os
from pathlib import Path
import runpy
import secrets
import shutil
import shlex
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[2]
cli = Path(sys.argv[1]).resolve()
lib = cli.parent.parent / "libexec/fastgentic"
suite = runpy.run_path(str(root / "scripts/pr10/store-conformance.py"))
cfgfile = Path(os.environ["LIMA_HOME"]) / "enterprise/ssh.config"


def write(p, v):
    p.write_text(json.dumps(v))


def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def call(cmd, **kwargs):
    return subprocess.check_output(cmd, timeout=1200, **kwargs)


def remote(text):
    return call(["ssh", "-F", cfgfile, "lima-enterprise", text])


with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    prefix = "/tmp/fg13-" + secrets.token_hex(8)
    container = "fg13-" + secrets.token_hex(8)
    remote("mkdir -m 700 " + prefix)
    try:
        with suite["fixture"](work / "store") as database:
            call([cli, "init", "hello"], cwd=work)
            site = work / "hello"
            key = work / "operations.pem"
            call(["openssl", "genpkey", "-algorithm", "ED25519", "-out", key])
            pub = call(["openssl", "pkey", "-in", key, "-pubout", "-outform", "DER"])[
                -32:
            ].hex()
            roots = {
                "operations": {
                    "public_key": pub,
                    "revoked": False,
                    "valid_until_unix_ms": 4102444800000,
                }
            }
            write(site / "production-trust.json", roots)
            config = json.loads((site / "fastgentic.json").read_bytes())
            config["signing"] = {
                "key_file": str(key),
                "key_id": "operations",
                "tenant": "acme",
                "valid_until_unix_ms": 4102444800000,
            }
            elf = root / "target/x86_64-unknown-linux-gnu/release/fastgentic-host"
            ingress = root / "target/x86_64-unknown-linux-musl/release/fastgentic-ingress"
            config["gcp"] = dict(
                project="example-project",
                service="fastgentic-test",
                region="europe-west1",
                repository="qualification",
                service_account="runtime@example-project.iam.gserviceaccount.com",
                identity="caller",
                public={"hello.echo": "echo"},
                trust="production-trust.json",
                deployment="prod.json",
                linux_host=str(elf),
                linux_host_sha256=sha(elf),
                runtime_base="gcr.io/distroless/base-debian13@sha256:b829eafe301110cc1d4e506c54a34d3bec972934911e26c10cbd2900f85ab252",
                linux_ingress=str(ingress),
                linux_ingress_sha256=sha(ingress),
                max_instances=1,
                scheduler_job="execution-tick",
                scheduler_target="https://dispatcher.example.test/tick",
                state_schema=1,
                secrets={
                    "/secrets/store/" + f: "ref-" + str(i) + ":1"
                    for i, f in enumerate(("password", "config.json", "ca.der"))
                },
                smoke={
                    "capability": "hello.echo",
                    "input": {"message": "hello"},
                    "expected": {"message": "hello"},
                },
            )
            write(site / "fastgentic.json", config)
            # Keep a direct echo for the smoke and add a flow with a durable nested effect.
            app = json.loads((site / "application.json").read_bytes())
            flow = copy.deepcopy(app["capabilities"]["echo"])
            app["capabilities"]["validate"] = copy.deepcopy(flow)
            flow["permissions"] = ["invoke:validate"]
            flow["config"]["steps"].insert(
                0,
                {
                    "op": "call",
                    "target": "validate",
                    "contract": "hello.validate@1",
                    "input": {"message": "message"},
                    "output": {"message": "message"},
                },
            )
            app["capabilities"]["checkpoint"] = flow
            write(site / "application.json", app)
            config["gcp"]["public"]["hello.checkpoint"] = "checkpoint"
            config["scopes"].extend(["invoke:checkpoint", "invoke:validate"])
            write(site / "fastgentic.json", config)
            call([cli, "build", "application.json", "-o", "application.wasm"], cwd=site)
            scopes = ["execution-store.manage", "fs:execution-store"]
            address = "127.0.0.1:49370"
            identities = {
                "store": {
                    "actor": "store",
                    "tenant": "acme",
                    "scopes": ["invoke:state", *scopes],
                },
                "caller": {
                    "actor": "caller",
                    "tenant": "acme",
                    "scopes": ["invoke:echo", "invoke:checkpoint", "invoke:validate"],
                },
            }
            write(
                work / "bindings.json",
                {
                    "identities": identities,
                    "routes": {
                        "state": {
                            "capability": "execution-store",
                            "contract": "local.execution-store@1",
                            "max_grants": [*scopes, "tcp:connect:" + address],
                            "provider_transport": {
                                "endpoint": address,
                                "required_scopes": scopes,
                            },
                            "files": [
                                {
                                    "scope": "fs:execution-store",
                                    "path": "/secrets/store",
                                    "guest_path": "/binding",
                                    "read_only": True,
                                }
                            ],
                        }
                    },
                },
            )
            infra = root / "target/pr-10/durable-profile/infrastructure.wasm"
            write(work / "lock.json", {"composed": sha(infra)})
            call([cli, "package-profile", "--component", infra, "--lock", work / "lock.json",
                  "--bindings", work / "bindings.json", "--signing-key", key, "--key-id", "operations",
                  "--tenant", "acme", "--expiry-ms", "4102444800000", "--output", site / "infra"],
                 cwd=site, env={**os.environ, "PATH": ""})
            dep = json.loads((site / "infra/deployment.json").read_bytes())
            for field in ("component", "release"):
                dep["routes"]["state"][field] = "infra/" + dep["routes"]["state"][field]
            for route, release in json.loads(
                (site / "application.routes.json").read_bytes()
            ).items():
                filename = route + ".release.json"
                write(site / filename, release)
                dep["routes"][route] = {
                    "component": "application.wasm",
                    "release": filename,
                }
            dep["resource_policy"] = json.loads(
                (lib / "resource-policy.json").read_bytes()
            )
            dep["execution_limits"] = {
                "fuel": 600000000,
                "deadline_ms": 120000,
                "dispatch_depth": 8,
            }
            dep["execution_store"] = {
                "route": "state",
                "contract": "local.execution-store@1",
                "identity": "store",
                "policy_ref": "prod",
            }
            write(site / "prod.json", dep)
            args = [cli, "deploy", "application.wasm", "--target", "gcp", "--dry-run"]
            plan = call(args, cwd=site, env={**os.environ, "PATH": ""})
            assert call(args, cwd=site) == plan
            print("deterministic plan", plan.decode(), flush=True)
            call(
                [
                    cli,
                    "package",
                    "application.wasm",
                    "--target",
                    "cloud-run",
                    "-o",
                    "image",
                ],
                cwd=site, env={**os.environ, "PATH": ""},
            )
            # Export only public signatures and verified components for the Linux release gate.
            if destination := os.environ.get("FASTGENTIC_PACKAGING_FIXTURE"):
                fixture = Path(destination)
                fixture.mkdir(parents=True, exist_ok=False)
                portable = {k: v for k, v in config["gcp"].items()
                            if k not in ("linux_host", "linux_ingress", "linux_host_sha256", "linux_ingress_sha256")}
                write(fixture / "fastgentic.json", {"gcp": portable})
                for name in ["prod.json", "production-trust.json", *[
                    route[k] for route in dep["routes"].values() for k in ("component", "release")
                ]]:
                    src = (site / name).resolve()
                    if not src.is_relative_to(site.resolve()) or src.suffix not in (".wasm", ".json"):
                        raise ValueError("invalid packaging fixture input")
                    dst = fixture / name
                    dst.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(src, dst)
            for filename in ("password", "config.json", "ca.der"):
                secret = (work / "store" / filename).read_bytes()
                assert all(
                    secret not in f.read_bytes() for f in (site / "image").iterdir()
                )
            call(
                [
                    "scp",
                    "-rq",
                    "-F",
                    cfgfile,
                    site / "image",
                    work / "store",
                    "lima-enterprise:" + prefix + "/",
                ]
            )
            print(
                "build",
                remote(
                    f"cd {prefix} && sudo podman build --platform linux/amd64 --pull=never -t {container} image | tail -1"
                ).decode(),
                flush=True,
            )
            remote(f"sudo podman save --format docker-archive -o {prefix}/image.tar {container} && sudo chmod 644 {prefix}/image.tar")
            call(["scp", "-q", "-F", cfgfile, f"lima-enterprise:{prefix}/image.tar", work / "image.tar"])
            call([sys.executable, root / "scripts/distribution/inspect_payload.py", "image", work / "image.tar"])
            volumes = " ".join(
                f"-v {prefix}/store/{f}:/run/fastgentic-volumes/{hashlib.sha256(('/secrets/store/'+f).encode()).hexdigest()}/value:ro"
                for f in ("password", "ca.der", "config.json")
            )
            remote(f"chmod 755 {prefix}/store; chmod 444 {prefix}/store/*")
            start = f"sudo podman run -d --name {container} --network host -e PORT=49513 -e RAYON_NUM_THREADS=2 {volumes} {container}"
            remote(start)

            def check(path, method="GET", payload=None):
                body = (
                    " -H 'Content-Type: application/json' --data "
                    + shlex.quote(json.dumps(payload or {"message": "hello"}))
                    if method == "POST"
                    else ""
                )
                return json.loads(
                    remote(
                        "curl --retry 12 --retry-connrefused --retry-delay 1 --max-time 240 -fsS"
                        + body
                        + " http://127.0.0.1:49513/"
                        + path
                    )
                )

            assert check("live") == {"live": True}
            assert check("health") == {"ready": True}
            res = check("invoke/hello.echo", "POST")
            assert json.loads(res["output_json"]) == {"message": "hello"}
            print("Linux image ready; authenticated-store smoke", res, flush=True)
            waiting = check("invoke/hello.checkpoint", "POST")
            assert waiting["status"] == "runnable", waiting
            remote(
                f"sudo podman stop {container} && sudo podman rm {container} && {start}"
            )
            assert check("health") == {"ready": True}
            # NOLOGIN role restricts discovery to the view in this disposable database.
            reader = database + "_reader"
            admin = suite["admin"]
            admin(f"CREATE ROLE {reader}")
            try:
                sql = (root / "deployment/dispatcher/ready.sql").read_text()
                suite["guest"](
                    "psql",
                    "-p",
                    "49370",
                    "-X",
                    "-q",
                    "-v",
                    "ON_ERROR_STOP=1",
                    "-v",
                    "tenant=acme",
                    "-v",
                    "actor=caller",
                    "-v",
                    "reader=" + reader,
                    "-d",
                    database,
                    stdin=sql.encode(),
                )

                def discover():
                    query = "SELECT id FROM fg_dispatch.ready ORDER BY sequence LIMIT 4"
                    value = admin(f"SET ROLE {reader}; " + query, database)
                    return value.decode().strip().splitlines()

                assert (
                    admin(
                        f"SELECT has_table_privilege('{reader}','fastgentic_state.executions','SELECT')",
                        database,
                    ).strip()
                    == b"f"
                )
                # Probe the app image and scheduler view across replacement. The separate
                # cloud-job image test drives the native dispatcher over authenticated HTTP.
                ready = discover()
                assert len(ready) == 1, ready
                result = check("resume", "POST", {"execution": ready[0]})
                assert result["execution"] == ready[0] and result["status"] == "completed"
                assert json.loads(result["output_json"]) == {"message": "hello"}
                assert discover() == []
                counts = admin(
                    "SELECT count(*),count(*) FILTER (WHERE state='receipt') FROM fastgentic_state.effects",
                    database,
                ).strip()
                assert counts == b"1|1", counts
                print(
                    "PostgreSQL checkpoint survived replacement; ready view returned 1 then 0 across resume; independently verified effects and receipts",
                    counts,
                    flush=True,
                )
            finally:
                admin(f"DROP OWNED BY {reader}", database)
                admin(f"DROP ROLE {reader}")
    finally:
        remote(
            f"sudo podman rm -f {container} >/dev/null 2>&1 || true; sudo podman rmi {container} >/dev/null 2>&1 || true; rm -rf {prefix}"
        )
