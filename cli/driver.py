"""Private workflow driver. Public arguments are parsed by the Rust executable."""
from functools import cache
import contextlib
import hashlib
import hmac
import json
import os
from pathlib import Path
import re
import runpy
import secrets
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time

LIB = Path(__file__).resolve().parent
SUFFIX = ".exe" if os.name == "nt" else ""
PUBLIC = LIB.parent.parent / ("bin/fastgentic" + SUFFIX)
SITE = Path(".fastgentic")
EXPIRY_MS = 2_000_000_000_000
MAX = 1 << 20
KEY = SITE / "development.pem"
CFG = Path("fastgentic.json")


def read(path):
    return json.loads(Path(path).read_bytes())


def write(path, value):
    Path(path).write_text(json.dumps(value, indent=2) + "\n")


def command(*args, data=None, seconds=240):
    proc = subprocess.run(
        args,
        input=data,
        capture_output=True,
        timeout=seconds,
        env={
            **os.environ,
            "P3_DEV_ROOT": str(LIB / "tools"),
            "RAYON_NUM_THREADS": os.environ.get("RAYON_NUM_THREADS", "4"),
        },
    )
    if proc.returncode:
        raise ValueError(
            f"{Path(args[0]).name}: {proc.stderr.decode(errors='replace')[-1500:].strip()}"
        )
    return proc.stdout


def sha(path):
    with Path(path).open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


@cache
def openssl():
    if sys.platform != "darwin":
        return "openssl"
    for executable in (shutil.which("openssl"), "/opt/homebrew/opt/openssl@3/bin/openssl",
                       "/usr/local/opt/openssl@3/bin/openssl"):
        if executable and os.access(executable, os.X_OK):
            version = command(executable, "version").split()
            if len(version) >= 2 and version[0] == b"OpenSSL" and version[1].startswith(b"3."):
                return executable
    raise ValueError("Install OpenSSL 3 with brew install openssl@3 or add its bin directory to PATH")


def init(path, example=None):
    template = None
    if example is not None:
        if not example.isascii() or not example.isalnum():
            raise ValueError("expected an alphanumeric example name")
        template = LIB / "examples" / example
        if not template.is_dir():
            raise ValueError(f"example {example!r} is unavailable in this release")

    path.mkdir(mode=0o700, parents=False)
    state = path / SITE
    state.mkdir(mode=0o700)
    command(openssl(), "genpkey", "-algorithm", "ED25519", "-out", path / KEY)
    pub = command(openssl(), "pkey", "-in", path / KEY, "-pubout", "-outform", "DER")
    write(
        state / "trust.json",
        {
            "development": {
                "public_key": pub[-32:].hex(),
                "revoked": False,
                "valid_until_unix_ms": EXPIRY_MS,
            }
        },
    )
    shutil.copyfile(LIB / "local.json", path / "infrastructure.json")
    write(
        path / CFG,
        {
            "environment": "local",
            "application": "application.wasm",
            "infrastructure": "infrastructure.wasm",
            "public": {"hello.echo": "echo"},
            "scopes": ["invoke:echo"],
        },
    )
    flow = {
        "fields": {"message": "text"},
        "inputs": ["message"],
        "steps": [
            {
                "op": "branch",
                "field": "message",
                "equals": "",
                "yes": [{"op": "reject"}],
                "no": [],
            }
        ],
        "outputs": {"message": "message"},
    }
    fixture = {"message": "hello"}
    write(path / "input.json", fixture)
    write(
        path / "application.json",
        {
            "schema_version": "1.0",
            "application_id": "hello",
            "version": "1.0.0",
            "capabilities": {
                "echo": {"kind": "fastgentic.flow@1", "config": flow, "permissions": []}
            },
            "exports": {"echo": {"protocols": []}},
            "tests": {
                "echo": {"capability": "echo", "input": fixture, "expected": fixture}
            },
        },
    )
    if template:
        for source in template.glob("*.json"):
            shutil.copyfile(source, path / source.name)
        definition = read(path / "application.json")
        config = read(path / CFG)
        exports = definition["exports"]
        config.update(public={definition["application_id"] + "." + cap: cap for cap in exports},
                      scopes=["invoke:" + cap for cap in exports])
        if (template / "registry").is_dir():
            shutil.copytree(template / "registry", state / "registry")
            config["registry"] = str(SITE / "registry")
        if (template / "seed.sqlite").is_file():
            shutil.copyfile(template / "seed.sqlite", state / "seed.sqlite")
            shutil.copytree(template / "statements", path / "statements")
            statements = sorted(p.stem for p in (path / "statements").glob("*.sql"))
            config["local_sql_statements"] = statements
            config["scopes"].extend(["fs:sql", "invoke:sql", *["sql:" + n for n in statements]])
        write(path / CFG, config)
    (path / ".gitignore").write_text(".fastgentic/\n*.wasm\n*.release.json\n*.oci/\n")
    return {"directory": str(path), "environment": "local"}


def sign(component, cap, contract, grants, folder):
    signer = read(CFG).get("signing")
    key = KEY if signer is None else Path(signer["key_file"])
    key_id = "development" if signer is None else signer["key_id"]
    tenant = "local" if signer is None else signer["tenant"]
    expiry = EXPIRY_MS if signer is None else int(signer["valid_until_unix_ms"])
    manifest = {
        "schema": 1,
        "abi": "fastgentic:runtime/application@0.1.0",
        "sha256": sha(component),
        "tenant": tenant,
        "capability": cap,
        "contract": contract,
        "max_grants": sorted(grants),
        "valid_until_unix_ms": expiry,
    }
    message = json.dumps(manifest, sort_keys=True, separators=(",", ":"))
    p = folder / "signing-message"
    p.write_text(message)
    signature = command(
        openssl(), "pkeyutl", "-sign", "-rawin", "-inkey", key, "-in", p
    )
    return {"manifest": message, "key_id": key_id, "signature": signature.hex()}


def name(s):
    if not re.fullmatch(r"[A-Za-z][A-Za-z0-9_-]{0,63}", s):
        raise ValueError("invalid capability or application identifier")
    return s


def build(source, output, validate=False):
    source = Path(source).resolve()
    config = read(CFG)
    definition = read(source)
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)
        product = folder / "compiled"
        if "application_id" in definition or "$include" in definition:
            registry = Path(
                os.environ.get(
                    "FASTGENTIC_REGISTRY", config.get("registry", LIB / "registry")
                )
            ).resolve()
            try:
                command(LIB / "fastgentic-compiler", "build", source, registry, product)
            except ValueError as e:
                raise ValueError(f"{source}: {e}") from e
            component = product / "application.wasm"
            canonical = read(product / "definition.json")
            app = name(canonical["application_id"])
            bindings = {
                name(k): (f"{app}.{k}@1", c["permissions"])
                for k, c in canonical["capabilities"].items()
            }
            first = next(iter(canonical["exports"]))
        else:
            if definition != read(LIB / "local.json"):
                raise ValueError(f"{source}: unregistered infrastructure profile")
            command(
                LIB / "fastgentic-compiler",
                "embed-definition",
                source,
                folder / "data.wat",
            )
            wasmtool = LIB / "tools/wasm-tools-1.264.0-aarch64-macos/wasm-tools"
            command(wasmtool, "parse", folder / "data.wat", "-o", folder / "data.wasm")
            component = folder / "infrastructure.wasm"
            command(
                LIB / "tools/wac/bin/wac",
                "compose",
                LIB / "local.wac",
                "--dep",
                f"fastgentic:data={folder/'data.wasm'}",
                "--dep",
                f"fastgentic:local={LIB/'local.wasm'}",
                "--dep",
                f"fastgentic:sqlite={LIB/'sqlite.wasm'}",
                "-o",
                component,
            )
            command(wasmtool, "validate", "--features", "all", component)
            first = "execution-store"
            bindings = {
                first: (
                    "local.execution-store@1",
                    ["execution-store.manage", "fs:state"],
                )
            }
        if validate:
            return {"source": str(source), "valid": True}
        output = Path(output).resolve()
        if output.suffix != ".wasm":
            raise ValueError("output requires a .wasm extension")
        output.parent.mkdir(parents=True, exist_ok=True)
        # Publish immutable signed metadata first, then switch the component atomically.
        releases = {}
        for cap, (contract, grants) in bindings.items():
            releases[cap] = sign(component, cap, contract, grants, folder)
        with tempfile.TemporaryDirectory(dir=output.parent) as stage:
            stage = Path(stage)
            with (stage / "wasm").open("wb") as f, component.open("rb") as g:
                shutil.copyfileobj(g, f)
            for suffix, obj in [
                (".release.json", releases[first]),
                (".routes.json", releases),
            ]:
                write(stage / "metadata", obj)
                (stage / "metadata").replace(output.with_suffix(suffix))
            (stage / "wasm").replace(output)
        return {
            "artifact": str(output),
            "sha256": sha(output),
            "capabilities": sorted(bindings),
        }


def deployment(artifact, config, state, folder):
    state.mkdir(mode=0o700, parents=True, exist_ok=True)
    infra = Path(config["infrastructure"]).resolve()
    if not infra.exists():
        build("infrastructure.json", infra)
    # Verify signatures and read exported definitions before exposing the service.
    for component in [artifact, infra]:
        command(PUBLIC, "inspect", component)
    routes = {}
    for cap, release in read(artifact.with_suffix(".routes.json")).items():
        cap = name(cap)
        if cap == "execution-store":
            raise ValueError("reserved store route")
        write(folder / (cap + ".json"), release)
        routes[cap] = {
            "component": str(artifact),
            "release": str(folder / (cap + ".json")),
        }
    routes["execution-store"] = {
        "component": str(infra),
        "release": str(infra.with_suffix(".release.json")),
        "infrastructure": True,
        "files": [
            {
                "scope": "fs:state",
                "path": str(state.resolve()),
                "guest_path": "/data",
                "read_only": False,
            }
        ],
    }
    if config.get("local_sql_statements"):
        if "sql" in routes:
            raise ValueError("application capability collides with the local sql provider")
        grants = ["fs:sql", *["sql:" + name(n) for n in config["local_sql_statements"]]]
        database = state.with_name(state.name + "-sql")
        database.mkdir(mode=0o700, exist_ok=True)
        if not (database / "business.sqlite").exists():
            with tempfile.NamedTemporaryFile(dir=database) as seed:
                with (SITE / "seed.sqlite").open("rb") as source:
                    shutil.copyfileobj(source, seed)
                seed.flush()
                try:
                    os.link(seed.name, database / "business.sqlite")
                except FileExistsError:
                    pass
        release = folder / "local-sql.release.json"
        write(release, sign(infra, "sql", "local.sql@1", grants, folder))
        routes["sql"] = dict(component=str(infra), release=str(release), infrastructure=True,
            files=[dict(scope="fs:sql", path=str(database.resolve()), guest_path="/data", read_only=False),
                   dict(scope="fs:sql", path=str(Path("statements").resolve()), guest_path="/statements", read_only=True)])
    result = {
        "routes": routes,
        "identities": {
            "caller": {
                "tenant": "local",
                "actor": "developer",
                "scopes": config["scopes"],
            },
            "store": {
                "tenant": "local",
                "actor": "store",
                "scopes": [
                    "invoke:execution-store",
                    "fs:state",
                    "execution-store.manage",
                ],
            },
        },
        "trust_roots": read(SITE / "trust.json"),
        "execution_store": {
            "identity": "store",
            "route": "execution-store",
            "contract": "local.execution-store@1",
            "policy_ref": "local",
        },
        "resource_policy": read(LIB / "resource-policy.json"),
        "execution_limits": {
            "deadline_ms": 60000,
            "fuel": 200000000,
            "dispatch_depth": 8,
        },
    }
    path = folder / "deployment.json"
    write(path, result)
    return path


def invoke_host(dep, identity, op, route, contract, payload, folder):
    if op == "resume":
        args = [route]
    else:
        p = folder / "request.json"
        write(p, payload)
        args = [route, contract, p]
    result = json.loads(command(LIB / "fastgentic-host", op, dep, identity, *args))
    if isinstance(result, dict) and result.get("status") in ("failed", "cancelled"):
        raise ValueError(
            "execution " + result["status"] + ": " + str(result.get("failure"))
        )
    return result


def app_tests(command):
    source = Path(command["source"])
    with tempfile.TemporaryDirectory() as temp:
        work = Path(temp)
        if command.get("deployment"):
            if source.suffix != ".wasm":
                raise ValueError(
                    "fixture deployment tests require the signed WASM path"
                )
            artifact = source.resolve(strict=True)
            tests = read(command["cases"])
            dep = Path(command["deployment"]).resolve(strict=True)
            identity = command["identity"]
        else:
            artifact = (work / "application.wasm").resolve()
            build(source, artifact)
            tests = read(source).get("tests")
            dep = deployment(artifact, read(CFG), work / "state", work)
            identity = "caller"
        if not isinstance(tests, dict) or not tests:
            raise ValueError("no declared tests")
        cfg = read(dep)
        if identity not in cfg["identities"]:
            raise ValueError("unknown fixture identity")
        for label, case in tests.items():
            if not isinstance(case, dict) or set(case) not in (
                {"input", "expected", "capability"},
                {"input", "expected_fields", "capability"},
            ):
                raise ValueError(f"tests.{label}: unsupported test contract")
            cap = case["capability"]
            route = cfg["routes"].get(cap)
            if not route or (dep.parent / route["component"]).resolve() != artifact:
                raise ValueError(f"tests.{label}: route outside selected application")
            contract = json.loads(read(dep.parent / route["release"])["manifest"])[
                "contract"
            ]
            result = invoke_host(
                dep, identity, "run", cap, contract, case["input"], work
            )
            for _ in range(32):
                if result.get("status") != "runnable":
                    break
                result = invoke_host(
                    dep, identity, "resume", result["execution"], None, None, work
                )
            if result.get("status") != "completed":
                raise ValueError(f"tests.{label}: execution did not complete")
            actual = json.loads(result["output_json"])
            if "expected_fields" in case:
                expected = case["expected_fields"]
                if (
                    not isinstance(actual, dict)
                    or not isinstance(expected, dict)
                    or not expected
                    or not expected.keys() <= actual.keys()
                ):
                    raise ValueError(f"tests.{label}: missing expected output fields")
                actual = {key: actual[key] for key in expected}
            else:
                expected = case["expected"]
            if json.dumps(actual, sort_keys=True) != json.dumps(
                expected, sort_keys=True
            ):
                raise ValueError(f"tests.{label}: output differs from expected")
        return {"passed": list(tests)}


@contextlib.contextmanager
def exclusive():
    with (SITE / "service.lock").open("a") as f:
        try:
            if os.name == "nt":
                import msvcrt
                f.seek(0)
                msvcrt.locking(f.fileno(), msvcrt.LK_NBLCK, 1)
            else:
                import fcntl
                fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except PermissionError as exc:
            raise ValueError("cannot acquire the local service lock") from exc
        except BlockingIOError:
            raise ValueError("a local service owns this project")
        yield


def frame(conn):
    raw = conn.makefile("rb").readline(MAX + 1)
    if len(raw) > MAX or not raw.endswith(b"\n"):
        raise ValueError("invalid message length")
    return json.loads(raw)


def send(conn, obj):
    data = json.dumps(obj).encode() + b"\n"
    if len(data) > MAX:
        raise ValueError("message exceeds limit")
    conn.sendall(data)


def endpoint():
    if os.name == "nt":
        # Keep the session secret in the user's profile even for a shared project.
        folder = Path(os.environ["LOCALAPPDATA"]) / "Fastgentic" / "Sessions"
        folder.mkdir(mode=0o700, parents=True, exist_ok=True)
        key = os.path.normcase(str(SITE.resolve())).encode()
        return folder / (hashlib.sha256(key).hexdigest() + ".json")
    # Unix socket path length on Darwin is 104 bytes.
    return SITE / "service.sock"


def serve(c, config, quiet):
    if c["profile"] != "local":
        raise ValueError("unknown local profile")
    artifact = Path(c["artifact"]).resolve()
    with exclusive(), tempfile.TemporaryDirectory() as temp, socket.socket(
        socket.AF_INET if os.name == "nt" else socket.AF_UNIX
    ) as listener:
        folder = Path(temp)
        if c["deployment"]:
            dep = Path(c["deployment"]).resolve()
            cfg = read(dep)
            identity = c["identity"]
            if identity not in cfg["identities"]:
                raise ValueError("select a configured identity")
            if not any(
                (dep.parent / r["component"]).resolve() == artifact
                for r in cfg["routes"].values()
            ):
                raise ValueError("artifact missing from deployment")
        else:
            dep = deployment(artifact, config, SITE / "state", folder)
            identity = "caller"
            cfg = read(dep)
        public = config["public"]
        contracts = {}
        for alias, route in public.items():
            r = cfg["routes"][route]
            m = json.loads(read(dep.parent / r["release"])["manifest"])
            if (dep.parent / r["component"]).resolve() != artifact:
                raise ValueError("public binding is outside selected application")
            contracts[alias] = (route, m["contract"])
        path = endpoint()
        path.unlink(missing_ok=True)
        if os.name == "nt":
            listener.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
            listener.bind(("127.0.0.1", 0))
            key = secrets.token_bytes(32)
            write(path, {"port": listener.getsockname()[1], "key": key.hex()})
        else:
            listener.bind(str(path))
            path.chmod(0o600)
        listener.listen(8)
        listener.settimeout(0.5)
        stopped = False

        def stop(*_):
            nonlocal stopped
            stopped = True

        signal.signal(signal.SIGTERM, stop)
        signal.signal(signal.SIGINT, stop)
        if not quiet:
            print(
                json.dumps({"endpoint": str(path), "capabilities": sorted(public)}),
                flush=True,
            )
        try:
            while not stopped:
                try:
                    conn, _ = listener.accept()
                except TimeoutError:
                    continue
                with conn:
                    conn.settimeout(10)
                    try:
                        if os.name == "nt":
                            nonce = secrets.token_bytes(32)
                            send(conn, {"challenge": nonce.hex()})
                            proof = frame(conn)
                            client_nonce = bytes.fromhex(proof["challenge"])
                            expected = hmac.digest(key, b"client" + nonce + client_nonce, "sha256")
                            if not hmac.compare_digest(expected.hex(), proof["proof"]):
                                raise ValueError("local service authentication failed")
                            send(conn, {"proof": hmac.digest(key, b"server" + nonce + client_nonce, "sha256").hex()})
                        request = frame(conn)
                        if request["op"] == "invoke":
                            route, contract = contracts[request["capability"]]
                            value = invoke_host(
                                dep,
                                identity,
                                "run",
                                route,
                                contract,
                                request["input"],
                                folder,
                            )
                        elif request["op"] == "resume":
                            value = invoke_host(
                                dep,
                                identity,
                                "resume",
                                request["execution"],
                                None,
                                None,
                                folder,
                            )
                        else:
                            raise ValueError("unsupported invocation")
                        reply = {"ok": value}
                    except (
                        KeyError,
                        TypeError,
                        ValueError,
                        OSError,
                        subprocess.SubprocessError,
                    ) as e:
                        reply = {"error": str(e)}
                    try:
                        send(conn, reply)
                    except OSError:
                        pass
        finally:
            path.unlink(missing_ok=True)


def client(request):
    with socket.socket(socket.AF_INET if os.name == "nt" else socket.AF_UNIX) as conn:
        conn.settimeout(245)
        if os.name == "nt":
            session = read(endpoint())
            key = bytes.fromhex(session["key"])
            conn.connect(("127.0.0.1", session["port"]))
            nonce = bytes.fromhex(frame(conn)["challenge"])
            client_nonce = secrets.token_bytes(32)
            send(conn, {"challenge": client_nonce.hex(), "proof": hmac.digest(
                key, b"client" + nonce + client_nonce, "sha256").hex()})
            expected = hmac.digest(key, b"server" + nonce + client_nonce, "sha256")
            if not hmac.compare_digest(expected.hex(), frame(conn)["proof"]):
                raise ValueError("invalid local service identity")
        else:
            conn.connect(str(endpoint()))
        send(conn, request)
        res = frame(conn)
    if "error" in res:
        raise ValueError(res["error"])
    return res["ok"]


def main():
    os.umask(0o077)
    opts = json.loads(sys.argv[1])
    c = opts["command"]
    op = c["op"]
    if opts["verbose"]:
        print("fastgentic " + op, file=sys.stderr)
    config = read(CFG) if CFG.exists() else {}
    env = opts["environment"] or config.get("environment", "local")
    if op in ("deploy", "rollback", "status", "logs"):
        result = cloud({**c, **c["cloud"]}, config)
    elif env != "local":
        raise ValueError("unsupported local environment")
    elif op == "init":
        result = init(Path(c["directory"]), c.get("example"))
    elif op == "sdk":
        result = runpy.run_path(str(LIB / "sdk_init.py"))["generate"](LIB, c["action"])
    elif op == "doctor":
        gcloud = shutil.which("gcloud")
        active = False
        if gcloud:
            auth = subprocess.run(
                [
                    gcloud,
                    "auth",
                    "list",
                    "--filter=status:ACTIVE",
                    "--format=value(account)",
                ],
                capture_output=True,
                timeout=20,
            )
            active = auth.returncode == 0 and bool(auth.stdout.strip())
        result = {
            "python": sys.version.split()[0],
            "openssl": command(openssl(), "version").decode().strip(),
            "gcloud_available": bool(gcloud),
            "gcloud_active_account_configured": active,
            "cloud_profile_configured": bool(config.get("gcp")),
            "wac": command(LIB / "tools/wac/bin/wac", "--version").decode().strip(),
            "wasm_tools": command(
                LIB / "tools/wasm-tools-1.264.0-aarch64-macos/wasm-tools", "--version"
            )
            .decode()
            .strip(),
            "project": CFG.is_file(),
            "tools": {
                n: sha(LIB / (n + SUFFIX if n.startswith("fastgentic-") else n))
                for n in (
                    "fastgentic-host",
                    "fastgentic-compiler",
                    "sqlite.wasm",
                    "local.wasm",
                )
            },
        }
    elif op in ("build", "validate"):
        result = build(c["source"], c.get("output"), op == "validate")
    elif op == "run":
        return serve(c, config, opts["quiet"])
    elif op == "invoke":
        result = client({**c, "input": read(c["input"])})
    elif op == "resume":
        result = client(c)
    elif op == "test":
        result = app_tests(c)
    elif op == "package":
        result = package(c, config)
    elif op == "reset":
        if not c["yes"]:
            raise ValueError("pass --yes to remove project execution history")
        with exclusive():
            state = SITE / "state"
            if state.exists():
                shutil.rmtree(state)
        result = {"reset": True}
    else:
        raise ValueError("unsupported operation")
    if not opts["quiet"]:
        print(json.dumps(result, indent=None if opts["json"] else 2))


def package(c, config):
    if c["target"] == "cloud-run":
        out = Path(c["output"]).resolve()
        if out.exists():
            raise ValueError("output already exists")
        with tempfile.TemporaryDirectory(dir=out.parent) as t:
            dest = Path(t) / "context"
            dest.mkdir()
            stamp = runpy.run_path(str(LIB / "cloud.py"))["image_context"](
                Path(c["artifact"]).resolve(), config["gcp"], dest, LIB, PUBLIC, command
            )
            dest.rename(out)
        return {"context": str(out), "release": stamp}
    if c["target"] != "oci":
        raise ValueError("supported package target: oci")
    app = Path(c["artifact"]).resolve()
    infra = Path(config["infrastructure"]).resolve()
    output = Path(c["output"]).resolve()
    with tempfile.TemporaryDirectory() as temp:
        work = Path(temp)
        dep = deployment(app, config, SITE / "state", work)
        cfg = read(dep)
        assets = work / "assets"
        assets.mkdir()
        shutil.copy2(app, assets / "application.wasm")
        shutil.copy2(infra, assets / "infrastructure.wasm")
        shutil.copy2(LIB / ("fastgentic-host" + SUFFIX), assets / "fastgentic-host")
        for route, r in cfg["routes"].items():
            sig = name(route) + ".release.json"
            command(PUBLIC, "inspect", r["component"], "--release", r["release"])
            shutil.copy2(r["release"], assets / sig)
            r["component"] = (
                "infrastructure.wasm" if r.get("infrastructure") else "application.wasm"
            )
            r["release"] = sig
            for mount in r.get("files", []):
                mount["path"] = "../../state"
        write(assets / "deployment.json", cfg)
        digest = runpy.run_path(str(LIB / "bundle.py"))["build"](assets, output, KEY)
    return {"layout": str(output), "manifest": str(digest), "profile": "local"}


def cloud(c, config):
    g = config.get("gcp", {})
    if c["target"] != "gcp":
        raise ValueError("expected target gcp")
    values = {}
    for key in ("project", "region", "service"):
        values[key] = c.get(key) or g.get(key)
        if not isinstance(values[key], str) or not re.fullmatch(
            r"[a-z][a-z0-9-]{1,61}[a-z0-9]", values[key]
        ):
            raise ValueError("set an explicit GCP " + key)
    project, region, service = (values[k] for k in ("project", "region", "service"))
    flags = ["--project", project, "--region", region]
    if c["op"] == "status":
        res = json.loads(
            command(
                "gcloud",
                "run",
                "services",
                "describe",
                service,
                *flags,
                "--format=json",
            )
        )
        status = res["status"]
        return {
            "endpoint": status.get("url"),
            "revision": status.get("latestReadyRevisionName"),
            "traffic": [
                {"revision": entry["revisionName"], "percent": entry["percent"]}
                for entry in status.get("traffic", [])
                if entry.get("percent", 0) > 0
            ],
            "ready": any(
                v.get("type") == "Ready" and v.get("status") == "True"
                for v in status.get("conditions", [])
            ),
        }
    if c["op"] == "logs":
        query = f'resource.type="cloud_run_revision" AND resource.labels.service_name="{service}" AND resource.labels.location="{region}"'
        return json.loads(
            command(
                "gcloud",
                "logging",
                "read",
                query,
                "--project",
                project,
                "--limit=100",
                "--format=json(timestamp,severity,resource.labels.revision_name,httpRequest.status)",
            )
        )
    api = runpy.run_path(str(LIB / "cloud.py"))
    if c["op"] == "deploy":
        return api["deploy"](
            c, g, values, Path(c["artifact"]).resolve(), LIB, PUBLIC, command
        )
    revision = c["revision"]
    if not re.fullmatch(re.escape(service) + r"-[a-z0-9-]{1,50}", revision):
        raise ValueError("revision must belong to the selected service")
    cmd = [
        "gcloud",
        "run",
        "services",
        "update-traffic",
        service,
        *flags,
        "--to-revisions",
        revision + "=100",
    ]
    if c["dry_run"]:
        return {
            **values,
            "command": cmd,
            "state_schema": g["state_schema"],
            "mutations": 0,
        }
    if not c["yes"]:
        raise ValueError("inspect --dry-run and pass --yes to restore traffic")
    previous = api["check_existing"](g, values)["status"]

    def schema(rev):
        data = api["read_cloud"](
            ["gcloud", "run", "revisions", "describe", rev, *flags]
        )
        if not any(
            x["type"] == "Ready" and x["status"] == "True"
            for x in data["status"]["conditions"]
        ):
            raise ValueError("revision is unready")
        labels = data["metadata"]["labels"]
        if labels.get("serving.knative.dev/service") != service:
            raise ValueError("foreign revision")
        return labels.get("fastgentic-schema")

    active = [x["revisionName"] for x in previous["traffic"] if x.get("percent", 0) > 0]
    if (
        not active
        or {schema(r) for r in [revision, *active]} != {str(g["state_schema"])}
        or g["state_schema"] != 1
    ):
        raise ValueError("incompatible revision schemas")
    api["read_cloud"](cmd)
    result = api["read_cloud"](
        ["gcloud", "run", "services", "describe", service, *flags]
    )
    if not any(
        x.get("revisionName") == revision and x.get("percent") == 100
        for x in result["status"]["traffic"]
    ):
        raise ValueError("rollback traffic not confirmed")
    return {"revision": revision, "traffic": 100}


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, OSError, subprocess.SubprocessError) as e:
        print(f"fastgentic: {e}", file=sys.stderr)
        sys.exit(1)
