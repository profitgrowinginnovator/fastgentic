"""Check the signed travel case store across local service restarts."""
import argparse
import json
from pathlib import Path
import sqlite3
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts/pr13"))
from acceptance import run, service


def check(cli, project):
    original = json.loads((project / "case.json").read_text())
    expected = {**original, "status": "awaiting_choice", "choice": ""}

    def invoke(route, sample):
        receipt = json.loads(run(cli, "invoke", route, "--input", sample, cwd=project))
        assert receipt["status"] == "completed", receipt
        return json.loads(receipt["output_json"])

    with service(cli, project, "application.wasm", "--profile", "local"):
        assert invoke("travel.open_case", "case.json") == expected
    with service(cli, project, "application.wasm", "--profile", "local"):
        assert invoke("travel.case_status", "lookup.json") == expected
        assert invoke("travel.open_case", "case.json") == expected
        conflict = project / "conflict.json"
        conflict.write_text(json.dumps({**original, "preference": "Different request"}))
        run(cli, "invoke", "travel.open_case", "--input", conflict, cwd=project, fail=True)
        assert invoke("travel.case_status", "lookup.json") == expected

        invalid = project / "invalid-choice.json"
        invalid.write_text(json.dumps({"case_id": original["case_id"], "choice": "unknown"}))
        run(cli, "invoke", "travel.choose", "--input", invalid, cwd=project, fail=True)
        selected = {**expected, "choice": "flight-1930", "status": "awaiting_manager"}
        assert invoke("travel.choose", "choose-flight.json") == selected
    with service(cli, project, "application.wasm", "--profile", "local"):
        assert invoke("travel.case_status", "lookup.json") == selected
        assert invoke("travel.choose", "choose-flight.json") == selected
        run(cli, "invoke", "travel.choose", "--input", "choose-train.json", cwd=project, fail=True)
        assert invoke("travel.case_status", "lookup.json") == selected

    db = project / ".fastgentic/state-sql/business.sqlite"
    with sqlite3.connect(db.as_uri() + "?mode=ro", uri=True) as con:
        assert con.execute("SELECT count(*) FROM disruption").fetchone() == (1,)
        assert con.execute("SELECT case_id,event FROM case_history ORDER BY sequence").fetchall() == [
            (original["case_id"], "case_opened"),
            (original["case_id"], "choice:flight-1930")
        ]
    with service(cli, project, "application.wasm", "--profile", "local"):
        second = {**original, "case_id": "TRIP2"}
        (project / "second-case.json").write_text(json.dumps(second))
        (project / "second-choice.json").write_text(json.dumps({"case_id": "TRIP2", "choice": "train-1840"}))
        assert invoke("travel.open_case", "second-case.json")["status"] == "awaiting_choice"
        assert invoke("travel.choose", "second-choice.json") == {
            **second, "choice": "train-1840", "status": "choice_recorded"
        }
    print("Case, original preferences and two audit events survived service replacement and retries")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    cli = parser.parse_args().cli.resolve()
    with tempfile.TemporaryDirectory(prefix="travel-case-", dir="/tmp") as tmp:
        work = Path(tmp)
        run(cli, "init", "trip", "--example", "travel", cwd=work)
        project = work / "trip"
        run(cli, "build", "application.json", "-o", "application.wasm", cwd=project)
        check(cli, project)
