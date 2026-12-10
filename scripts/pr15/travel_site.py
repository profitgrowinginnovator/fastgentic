"""Bindings for an isolated, synthetic travel qualification site."""
import hashlib
import json
from pathlib import Path
import secrets
import shutil
import sqlite3
import subprocess
import sys

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "scripts/pr12"))
from fixture import Site, binding, mount
from profile_assets import sha, write


class TravelSite(Site):
    def __init__(self, work, port, *, showcase=False):
        self.work = work
        self.host = root / "target/pr-15/runtime/fastgentic-host"
        pins = json.loads((root / "scripts/binstall/v0.1.0.json").read_bytes())[
            "platforms"
        ]["macos-arm64"]
        if sha(self.host) != pins["fastgentic-host"]:
            raise ValueError("Unexpected release host digest. Run demo.sh prepare.")
        meta = work / "site.json"
        if meta.exists():
            saved = json.loads(meta.read_bytes())
            self.token = saved["token"]
            self.port = saved["port"]
            self.run_config = work / "execute.json"
            self.index_config = work / "indexer.json"
            self.read_config = work / "read.json"
            self.history_config = work / "history.json"
            return
        self.port = port
        self.token = secrets.token_hex(24)
        self.key = work / "signing.pem"
        subprocess.run(
            ["openssl", "genpkey", "-algorithm", "ED25519", "-out", self.key],
            check=True,
            timeout=10,
        )
        travel = root / "examples/travel"
        built = root / ("target/pr-16" if showcase else "target/pr-15")
        infrastructure = built / "travel-infrastructure.wasm"
        caps = json.loads((built / "travel/definition.json").read_bytes())[
            "capabilities"
        ]
        for name in ("state", "sql", "index", "research", "booking"):
            (work / name).mkdir()
        shutil.copytree(travel / "statements", work / "statements")
        shutil.copytree(
            travel / "approval/statements", work / "statements", dirs_exist_ok=True
        )
        with sqlite3.connect(work / "sql/business.sqlite") as db:
            schema = (travel / "schema.sql").read_text()
            db.executescript(schema.replace("FG101", "FG216") if showcase else schema)
            db.executescript((travel / "approval/migration.sql").read_text())
            if showcase:
                db.executescript((travel / "centre/schema.sql").read_text())
                shutil.copytree(
                    travel / "centre/statements",
                    work / "statements",
                    dirs_exist_ok=True,
                )
        for role, address in [("research", 49313), ("booking", 49314)]:
            token = secrets.token_hex(24)
            write(
                work / role / "connection.json",
                {"address": f"127.0.0.1:{address}", "bearer": token},
            )
            write(
                work / (role + ".json"),
                {
                    "port": address,
                    "bearer": token,
                    "role": role,
                    "simulate_sold_out": showcase,
                },
            )
        business = caps["itinerary"]["permissions"]
        listen = [
            "delegate:itinerary",
            "tcp:listen:127.0.0.1:" + str(port),
            "http:token-sha256:" + hashlib.sha256(self.token.encode()).hexdigest(),
        ]
        ingress = [*listen, "invoke:itinerary", *business]
        observer = [*listen, "fs:history", "execution:observe-own"]
        manage = ["fs:state", "execution-store.manage"]
        rag = [s for s in caps["policies"]["permissions"] if s != "invoke:policy-index"]
        index_grants = [*rag, "index:write"]
        scopes = {
            "api": [
                "invoke:a2a",
                "invoke:view_itinerary",
                "cancel:itinerary",
                *caps["view_itinerary"]["permissions"],
                *ingress,
                *observer,
            ],
            "store": ["invoke:state", *manage],
            "indexer": ["invoke:policy-index", *index_grants],
            "traveller": ["deliver:traveller_decision"],
            "manager": ["deliver:manager_decision"],
        }
        if showcase:
            scopes["reconciler"] = ["invoke:state", "execution.reconcile", *manage]
            scopes["specialist"] = ["deliver:specialist_decision"]
            scopes["traveller"].append("deliver:replacement_decision")
        self.ids = {
            a: dict(actor=a, tenant="synthetic", scopes=sorted(set(v)))
            for a, v in scopes.items()
        }
        sql_grants = [
            "fs:sql",
            *["sql:" + p.stem for p in (work / "statements").glob("*.sql")],
        ]
        routes = {
            "a2a": binding("a2a", "adapter.a2a@1", ingress),
            "state": binding(
                "execution-store",
                "local.execution-store@1",
                manage,
                [mount("fs:state", work / "state", "/data", False)],
            ),
            "sql": binding(
                "sql",
                "local.sql@1",
                sql_grants,
                [
                    mount("fs:sql", work / "sql", "/data", False),
                    mount("fs:sql", work / "statements", "/statements"),
                ],
            ),
            "policy-index": binding(
                "policy-index",
                "local.policy-index@1",
                index_grants,
                [mount("fs:policy-index", work / "index", "/data", False)],
            ),
        }
        for role in ("research", "booking"):
            cap = caps["reserve" if role == "booking" else "research"]
            grants = [
                g
                for g in cap["permissions"]
                if g.startswith(("mcp:tool:", "fs:mcp-client"))
            ]
            grants.append(
                "tcp:connect:127.0.0.1:" + str(49314 if role == "booking" else 49313)
            )
            routes[role + "_supplier"] = binding(
                "mcp-client",
                "local.mcp-client@1",
                grants,
                [mount("fs:mcp-client", work / role, "/peer")],
            )
        self.deploy = self.sign("infrastructure", infrastructure, routes, True)
        self.deploy["resource_policy"] = json.loads(
            (root / "examples/infrastructure/resource-policy.json").read_bytes()
        )
        policy = self.deploy["resource_policy"]
        # Three live application calls: itinerary -> researcher -> case record or knowledge.
        policy["application"]["tenant_reservations"]["synthetic"] = {
            "stores": 3,
            "memory_bytes": 3 * 134217728,
            "table_elements": 3 * 128000,
        }
        policy["infrastructure_routes"] = sorted(routes)
        self.deploy["execution_limits"] = dict(
            deadline_ms=120000, fuel=600000000, dispatch_depth=8
        )
        self.deploy["routes"].update(
            self.sign(
                "application",
                built / "travel/application.wasm",
                {
                    k: binding(k, "travel." + k + "@1", v["permissions"])
                    for k, v in caps.items()
                },
                False,
            )["routes"]
        )
        self.run_config = self.config(
            "execute", list(self.deploy["routes"]), durable=True
        )
        if showcase:
            admin = self.sign(
                "booking-reconciliation",
                infrastructure,
                {
                    "state": binding(
                        "execution-store",
                        "local.execution-store@1",
                        [*manage, "execution.reconcile"],
                        [mount("fs:state", work / "state", "/data", False)],
                    )
                },
                True,
            )
            write(
                work / "reconciler.json",
                {
                    **self.deploy,
                    "routes": admin["routes"],
                    "identities": {"reconciler": self.ids["reconciler"]},
                },
            )
        self.index_config = self.config("indexer", ["policy-index"])
        view = self.sign(
            "observation",
            infrastructure,
            {
                "a2a": binding(
                    "a2a",
                    "adapter.a2a@1",
                    observer,
                    [mount("fs:history", work / "state", "/data", True)],
                )
            },
            True,
        )
        history_grants = ["fs:history", "execution:observe-own"]
        if showcase:
            for target in ("research_supplier", "booking_supplier", "policies"):
                history_grants.append("observe-input-digest:" + target)
            for target, fields in {
                "research_supplier": [
                    "isError",
                    "structuredContent/status",
                    "structuredContent/origin",
                    "structuredContent/destination",
                ],
                "booking_supplier": [
                    "isError",
                    "structuredContent/reference",
                    "structuredContent/option",
                ],
                "policies": ["citations/0/id", "citations/0/version"],
            }.items():
                history_grants.extend(
                    "observe-field:" + target + ":/" + field for field in fields
                )
        history = self.sign(
            "history-observer",
            infrastructure,
            {
                "history": binding(
                    "execution-store",
                    "local.execution-history@1",
                    history_grants,
                    [mount("fs:history", work / "state", "/data", True)],
                )
            },
            True,
        )
        self.history_config = work / "history.json"
        ids = {
            **self.ids,
            "api": {**self.ids["api"], "scopes": ["invoke:history", *history_grants]},
        }
        write(
            self.history_config,
            {**self.deploy, "identities": ids, "routes": history["routes"]},
        )
        self.read_config = work / "read.json"
        write(self.read_config, {**self.deploy, "routes": view["routes"]})
        write(meta, {"token": self.token, "port": self.port})

    def snapshot(self, execution):
        return self.call(
            "run",
            self.history_config,
            "api",
            "history",
            "local.execution-history@1",
            self.payload({"op": "observe", "execution": execution}),
        )["snapshot"]

    def case(self, case_id):
        receipt = self.call(
            "run",
            self.run_config,
            "api",
            "view_itinerary",
            "travel.view_itinerary@1",
            self.payload({"case_id": case_id}),
        )
        if receipt["status"] != "completed":
            raise RuntimeError("Unable to read the current case")
        return json.loads(receipt["output_json"])
