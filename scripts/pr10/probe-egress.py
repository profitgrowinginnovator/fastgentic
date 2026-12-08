"""Compare PostgreSQL SSLRequest at direct and nested signed provider ingress."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import subprocess
import tempfile

root = Path(__file__).resolve().parents[2]
out = root / "target/pr-10"
host = root / "target/pr-09/qualified/fastgentic-host"
dev = Path(os.environ.get("P3_DEV_ROOT", "/private/tmp/fastgentic-p3-qualification"))
package = runpy.run_path(str(root / "scripts/package-infrastructure.py"))["package"]


def sha(file):
    return hashlib.sha256(file.read_bytes()).hexdigest()


def write(path, obj):
    path.write_text(json.dumps(obj))


def check(work, candidate=None, provider_file=False):
    assert (
        sha(host) == "9e94dfe43e5a6bfbb28075e085c92113bdbaad49e106caab912b18dca57fa162"
    )
    provider = root / "target/wasm32-wasip3/debug/fastgentic-postgres-egress-probe.wasm"
    app = root / "target/pr-06/application/application.wasm"
    definition = json.loads((app.parent / "definition.json").read_bytes())
    business = definition["capabilities"]["save"]["permissions"]
    endpoint = "tcp:connect:127.0.0.1:49370"
    assert endpoint not in business
    composed = out / "postgres-transport-probe.wasm"
    subprocess.run(
        [
            dev / "wac/bin/wac",
            "compose",
            root / "examples/infrastructure/local.wac",
            "--dep",
            f"fastgentic:local={root}/target/pr-09/guests/local-infrastructure.wasm",
            "--dep",
            f"fastgentic:data={root}/target/pr-09/human-profile/definition.wasm",
            "--dep",
            f"fastgentic:sqlite={provider}",
            "-o",
            composed,
        ],
        check=True,
        timeout=90,
    )
    subprocess.run(
        [
            dev / "wasm-tools-1.264.0-aarch64-macos/wasm-tools",
            "validate",
            "--features",
            "all",
            composed,
        ],
        check=True,
        timeout=60,
    )
    identities = {
        "operator": {
            "tenant": "acme",
            "actor": "operator",
            "scopes": business + [endpoint, "invoke:save"],
        }
    }
    key = work / "test-key"
    subprocess.run(
        ["openssl", "genpkey", "-algorithm", "ED25519", "-out", key],
        check=True,
        timeout=10,
    )

    def bind(wasm, name, contract, grants, transport=None):
        folder = work / name
        write(work / "pins", dict(composed=sha(wasm)))
        write(
            work / "bindings",
            dict(
                identities=identities,
                routes={
                    name: dict(
                        capability=name,
                        contract=contract,
                        max_grants=grants,
                        **({"provider_transport": transport} if transport else {}),
                    )
                },
            ),
        )
        package(
            wasm,
            work / "pins",
            work / "bindings",
            key,
            "test",
            "acme",
            4102444800000,
            folder,
        )
        config = json.loads((folder / "deployment.json").read_bytes())
        route = config["routes"][name]
        for field in ("component", "release"):
            route[field] = str(folder / route[field])
        return config

    business_max = business.copy()
    transport = None
    if candidate:
        identities["operator"]["scopes"].remove(endpoint)
        identities["operator"]["scopes"].append("invoke:other")
        business_max.append("invoke:other")
        transport = dict(
            endpoint="127.0.0.1:49370", required_scopes=["sql:save_invoice"]
        )
    cfg = bind(composed, "sql", "local.sql@1", business_max + [endpoint], transport)
    business_config = bind(app, "save", "invoice.save@1", business)
    cfg["routes"].update(business_config["routes"])
    cfg["routes"]["save"]["infrastructure"] = False
    write(work / "config", cfg)
    for name, contract, payload, rc in [
        ("sql", "local.sql@1", {}, 0),
        (
            "save",
            "invoice.save@1",
            dict(id="synthetic", supplier="sample", total=21),
            1,
        ),
    ]:
        write(work / "request", payload)
        cmd = [
            candidate or host,
            "run",
            work / "config",
            "operator",
            name,
            contract,
            work / "request",
        ]
        run = subprocess.run(
            cmd,
            capture_output=True,
            text=True,
            timeout=120,
            env={**os.environ, "RAYON_NUM_THREADS": "4"},
        )
        print(name, run.returncode, run.stdout.strip(), run.stderr.strip(), flush=True)
        assert run.returncode == rc
        if rc:
            # The negotiation probe returns no SQL rows. After reaching PostgreSQL
            # the signed invoice therefore rejects its response as incompatible.
            assert json.loads(run.stderr.splitlines()[-1])["code"] == (
                "incompatible" if candidate else "denied"
            )
        else:
            assert json.loads(run.stdout) == {"postgres_ssl_response": "S"}
    if candidate:
        import copy
        import socket

        cfg["routes"]["other"] = dict(cfg["routes"]["sql"])
        cfg["routes"]["other"].pop("provider_transport")
        # Synthetic bytes stand in for the provider credential. Do not return them.
        credentials = work / "credentials"
        credentials.mkdir()
        (credentials / "marker").write_bytes(b"probe")
        cfg["routes"]["sql"]["files"] = [
            dict(
                scope="fs:sql",
                path=str(credentials),
                guest_path="/binding",
                read_only=True,
            )
        ]
        write(work / "config", cfg)
        for payload, expected, code in [
            ("visible", "false", 0),
            ("forward", "denied", 1),
        ]:
            write(work / "request", payload)
            result = subprocess.run(
                [
                    candidate,
                    "run",
                    work / "config",
                    "operator",
                    "sql",
                    "local.sql@1",
                    work / "request",
                ],
                capture_output=True,
                text=True,
                timeout=90,
            )
            print(
                payload,
                result.returncode,
                result.stdout.strip(),
                result.stderr.strip(),
                flush=True,
            )
            assert result.returncode == code and expected in (
                result.stderr if code else result.stdout
            )

        def observe(route, request, expected):
            write(work / "request", request)
            result = subprocess.run(
                [
                    candidate,
                    "run",
                    work / "config",
                    "operator",
                    route,
                    "local.sql@1",
                    work / "request",
                ],
                check=True,
                capture_output=True,
                text=True,
                timeout=90,
            )
            assert json.loads(result.stdout) is expected
            print(route, request, result.stdout.strip(), flush=True)

        observe("sql", "credential", True)
        observe("other", "credential", False)
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            listener.listen(1)
            listener.settimeout(0.2)
            observe("sql", f"port-{listener.getsockname()[1]}", False)
            try:
                listener.accept()[0].close()
                raise AssertionError("unbound port received a connection")
            except TimeoutError:
                pass
        write(work / "request", {})

        def denied(label, mutate, expected):
            changed = copy.deepcopy(cfg)
            mutate(changed)
            write(work / "config", changed)
            result = subprocess.run(
                [
                    candidate,
                    "run",
                    work / "config",
                    "operator",
                    "sql",
                    "local.sql@1",
                    work / "request",
                ],
                capture_output=True,
                text=True,
                timeout=90,
            )
            assert result.returncode == 1 and expected in result.stderr, (
                label,
                result.stderr,
            )
            print(label, result.returncode, result.stderr.strip(), flush=True)

        denied(
            "revoked binding",
            lambda c: c["routes"]["sql"].pop("provider_transport"),
            "denied",
        )
        denied(
            "missing business grant",
            lambda c: c["identities"]["operator"]["scopes"].remove("sql:save_invoice"),
            "denied",
        )
        denied(
            "application route",
            lambda c: c["routes"]["sql"].update(infrastructure=False),
            "current infrastructure route",
        )
        for field in ["sha256", "tenant", "contract", "route", "capability"]:
            denied(
                "mismatched " + field,
                lambda c: c["routes"]["sql"]["provider_transport"].update(
                    {field: "incorrect"}
                ),
                "manifest",
            )
        if provider_file:
            cfg["routes"]["sql"]["files"][0]["scope"] = "sql:save_invoice"
            write(work / "config", cfg)
            observe("sql", "credential", True)
            observe("other", "credential", False)
            denied(
                "writable logical-scope credential",
                lambda c: c["routes"]["sql"]["files"][0].update(read_only=False),
                "manifest",
            )
            denied(
                "logical mount without bound provider",
                lambda c: c["routes"]["sql"].pop("provider_transport"),
                "manifest",
            )
            cfg["identities"]["operator"]["scopes"].remove("sql:save_invoice")
            write(work / "config", cfg)
            observe("sql", "credential", False)
    print(
        "host",
        sha(candidate or host),
        "invoice",
        sha(app),
        "WAC probe",
        sha(composed),
        flush=True,
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        import argparse

        parser = argparse.ArgumentParser()
        parser.add_argument("--candidate", type=Path)
        parser.add_argument("--provider-file", action="store_true")
        args = parser.parse_args()
        check(Path(tmp), args.candidate, args.provider_file)
