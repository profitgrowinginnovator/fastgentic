"""Private, signed PR-12 deployments under the qualified Wasmtime 51 host."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import secrets
import shutil
import sqlite3
import subprocess
import time
from profile_assets import example, native, out, pins, root, sha, write

package = runpy.run_path(str(root / "scripts/package-infrastructure.py"))["package"]
model_addr = "127.0.0.1:49312"
peer_addr = "127.0.0.1:49313"


def mount(scope, path, guest, ro=True):
    return dict(scope=scope, path=str(path), guest_path=guest, read_only=ro)


def binding(name, contract, grants, files=()):
    return dict(
        capability=name,
        contract=contract,
        max_grants=sorted(set(grants)),
        files=list(files),
    )


class Site:
    def __init__(self, work, ports=(), embedded_infrastructure=None, state_directory=None):
        self.work = work
        state_directory = state_directory or work / "state"
        self.host = native / "fastgentic-host"
        assert sha(self.host) == pins["fastgentic-host"]
        self.token = secrets.token_hex(24)
        self.peer_token = secrets.token_hex(24)
        self.caps = json.loads((out / "application/definition.json").read_bytes())[
            "capabilities"
        ]
        lookup = json.loads((out / "dispatch/definition.json").read_bytes())[
            "capabilities"
        ]["lookup"]["permissions"]
        for name in ("state", "sql", "statements", "index", "peer"):
            (work / name).mkdir()
        shutil.copyfile(example / "read_node.sql", work / "statements/read_node.sql")
        with sqlite3.connect(work / "sql/business.sqlite") as db:
            db.executescript(
                "CREATE TABLE device(node TEXT PRIMARY KEY, link TEXT NOT NULL, engineer TEXT NOT NULL); INSERT INTO device VALUES('edge-a','down','field-tech'); PRAGMA user_version=1"
            )
        write(
            work / "peer/connection.json",
            dict(address=peer_addr, bearer=self.peer_token),
        )
        sql = self.caps["topology"]["permissions"]
        rag = self.caps["playbooks"]["permissions"]
        token = "http:token-sha256:" + hashlib.sha256(self.token.encode()).hexdigest()
        ingress = [
            token,
            "delegate:topology",
            "invoke:topology",
            *sql,
            *["tcp:listen:127.0.0.1:" + str(p) for p in ports],
        ]
        manage = ["execution-store.manage", "fs:state"]
        scopes = {
            "noc": [
                "invoke:incident",
                "cancel:incident",
                "invoke:lookup",
                "cancel:lookup",
                *lookup,
                *self.caps["incident"]["permissions"],
            ],
            "indexer": ["invoke:policy-index", *rag, "index:write"],
            "store": ["invoke:state", *manage],
            "field-tech": ["deliver:field-edge-a"],
            "visitor": ["invoke:incident"],
            "api": ["invoke:a2a", "invoke:ag-ui", *ingress],
            "limited": [
                "invoke:a2a",
                *[g for g in ingress if g != "delegate:topology"],
            ],
        }
        self.ids = {
            k: dict(tenant="synthetic", actor=k, scopes=sorted(set(v)))
            for k, v in scopes.items()
        }
        self.key = work / "key"
        subprocess.run(
            ["openssl", "genpkey", "-algorithm", "ED25519", "-out", self.key],
            check=True,
            timeout=10,
        )
        infra = {
            "a2a": binding("a2a", "adapter.a2a@1", ingress),
            "ag-ui": binding("ag-ui", "adapter.ag-ui@1", ingress),
            "state": binding(
                "execution-store",
                "local.execution-store@1",
                manage,
                [mount("fs:state", state_directory, "/data", False)],
            ),
            "sql": binding(
                "sql",
                "local.sql@1",
                sql,
                [
                    mount("fs:sql", work / "sql", "/data", False),
                    mount("fs:sql", work / "statements", "/statements"),
                ],
            ),
            "policy-index": binding(
                "policy-index",
                "local.policy-index@1",
                [*rag, "index:write"],
                [mount("fs:policy-index", work / "index", "/data", False)],
            ),
            "model": binding(
                "model", "local.model@1", ["model:assess", "tcp:connect:" + model_addr]
            ),
            "mcp-client": binding(
                "mcp-client",
                "local.mcp-client@1",
                [
                    "fs:mcp-client",
                    "mcp:tool:maintenance_window",
                    "tcp:connect:" + peer_addr,
                ],
                [mount("fs:mcp-client", work / "peer", "/peer")],
            ),
        }
        if embedded_infrastructure is not None:
            observe = ["execution:observe-own", "fs:history"]
            for actor in ("noc", "visitor"):
                self.ids[actor]["scopes"].extend(["invoke:history", *observe])
            self.ids["noc"]["scopes"].extend(["invoke:start","execution:share-reference"])
            infra["history"] = binding("execution-store", "local.execution-history@1", [*observe,"execution:share-reference"],
                                       [mount("fs:history",state_directory,"/data",True)])
        self.deploy = self.sign("infra", embedded_infrastructure or out / "infrastructure.wasm", infra, True)
        self.deploy["routes"].update(
            self.sign(
                "network",
                out / "application/application.wasm",
                {
                    k: binding(k, "network." + k + "@1", v["permissions"])
                    for k, v in self.caps.items()
                },
                False,
            )["routes"]
        )
        self.deploy["routes"].update(
            self.sign(
                "dispatch",
                out / "dispatch/application.wasm",
                {"lookup": binding("lookup", "dispatch.lookup@1", lookup)},
                False,
            )["routes"]
        )
        self.deploy["execution_limits"] = dict(
            deadline_ms=120000, fuel=600000000, dispatch_depth=8
        )
        self.deploy["resource_policy"] = json.loads(
            (root / "examples/infrastructure/resource-policy.json").read_bytes()
        )

    def sign(self, name, component, routes, infra):
        write(self.work / "bindings", dict(identities=self.ids, routes=routes))
        write(self.work / "lock", dict(composed=sha(component)))
        dest = self.work / name
        package(
            component,
            self.work / "lock",
            self.work / "bindings",
            self.key,
            "test",
            "synthetic",
            4102444800000,
            dest,
        )
        cfg = json.loads((dest / "deployment.json").read_bytes())
        for route in cfg["routes"].values():
            for field in ("component", "release"):
                route[field] = str(dest / route[field])
            route["infrastructure"] = infra
        return cfg

    def config(self, name, routes, durable=False):
        cfg = {**self.deploy, "routes": {k: self.deploy["routes"][k] for k in routes}}
        if durable:
            cfg["routes"]["state"] = self.deploy["routes"]["state"]
            cfg["execution_store"] = dict(
                identity="store",
                route="state",
                contract="local.execution-store@1",
                policy_ref="network",
            )
        p = self.work / (name + ".json")
        write(p, cfg)
        return p

    def payload(self, obj):
        p = self.work / (secrets.token_hex(8) + ".json")
        write(p, obj)
        return p

    def call(self, *args, denied=False):
        start = time.monotonic()
        p = subprocess.run(
            [self.host, *args],
            capture_output=True,
            text=True,
            timeout=220,
            env={**os.environ, "RAYON_NUM_THREADS": "4"},
        )
        print(
            args[0],
            args[2],
            round(time.monotonic() - start, 3),
            p.returncode,
            p.stdout.strip() or p.stderr.splitlines()[-2:],
            flush=True,
        )
        if denied:
            assert p.returncode != 0 and "Denied" in p.stderr, p.stderr
            return
        assert p.returncode == 0, p.stderr
        return json.loads(p.stdout)
