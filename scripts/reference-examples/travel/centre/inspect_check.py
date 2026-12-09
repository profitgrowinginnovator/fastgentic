"""Verify owner-scoped inspection on a consistent copy of a real showcase database."""
import json
from pathlib import Path
import sqlite3
import sys
import tempfile

from server import TravelSite, verified_input


def check(session):
    saved = json.loads((session / "browser-case.json").read_bytes())
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        site = TravelSite(work, 49318, showcase=True)
        with sqlite3.connect(
            (session / "state/executions.sqlite").resolve().as_uri() + "?mode=ro",
            uri=True,
        ) as source, sqlite3.connect(work / "state/executions.sqlite") as db:
            source.backup(db)
        config = json.loads(site.history_config.read_bytes())
        ids = config["identities"]
        ids["bare"] = {
            **ids["api"],
            "scopes": ["invoke:history", "execution:observe-own", "fs:history"],
        }
        ids["other"] = {**ids["api"], "actor": "other"}
        ids["elsewhere"] = {**ids["api"], "tenant": "another-tenant"}
        path = work / "observation-test.json"
        path.write_text(json.dumps(config))

        def observe(who, value):
            return site.call(
                "run",
                path,
                who,
                "history",
                "local.execution-history@1",
                site.payload(value),
            )

        query = {"op": "list_owned"}
        found = []
        while True:
            page = observe("api", query)
            found.extend(item["id"] for item in page["executions"])
            if not page["more"]:
                break
            query["after"] = found[-1]
        assert found == sorted(set(found)) and saved["task"] in found
        assert observe("other", {"op": "list_owned"})["executions"] == []
        # An untrusted tenant may be rejected before the guest is reached.
        try:
            page = observe("elsewhere", {"op": "list_owned"})
        except AssertionError as error:
            assert json.loads(str(error))["code"] == "denied"
        else:
            assert page["executions"] == []
        effects = observe("api", {"op": "inspect_effects", "execution": saved["task"]})[
            "effects"
        ]
        flight = next(e for e in effects if e["id"].endswith(":flight_status"))
        assert flight["fields"]["/structuredContent/origin"] == "Amsterdam"
        approved = verified_input(
            flight, {"original_flight": "FG216"}, flight["input_digest"]
        )
        assert approved["params"]["arguments"] == {"flight": "FG216"}
        assert (
            verified_input(flight, {"original_flight": "FG101"}, flight["input_digest"])
            is None
        )
        bare = observe("bare", {"op": "inspect_effects", "execution": saved["task"]})[
            "effects"
        ]
        assert bare and all(set(e) == {"id", "target", "state"} for e in bare)
        print("Owner-scoped execution discovery and redacted effect inspection passed.")


if __name__ == "__main__":
    check(Path(sys.argv[1]))
