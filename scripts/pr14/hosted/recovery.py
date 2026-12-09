"""Inspect durable synthetic rows independently across the iOS backend restart."""
import hashlib
import http.client
import json
import os
from pathlib import Path
import signal
import sqlite3
import subprocess
import sys
import time

stage, evidence = sys.argv[1], Path(sys.argv[2])
port = int(sys.argv[3]) if len(sys.argv) == 4 else 49414
work = Path(os.environ["RUNNER_TEMP"])
database = work / "state/executions.sqlite"
token = work / "mobile-token"


def rows():
    with sqlite3.connect(database.as_uri() + "?mode=ro", uri=True) as db:
        db.execute("BEGIN")  # Both tables must come from one SQLite snapshot.
        result = {}
        for table, order in (("executions", "tenant,id"), ("effects", "tenant,execution,effect_id")):
            items = db.execute(f"SELECT * FROM {table} ORDER BY {order}").fetchall()
            if not items:
                raise ValueError("expected durable " + table)
            result[table] = {"count": len(items), "sha256": hashlib.sha256(json.dumps(items).encode()).hexdigest()}
        return result


if stage in ("checkpoint", "verify"):
    saved = evidence / "ios-durable-before.json"
    report = rows()
    output = saved if stage == "checkpoint" else evidence / "ios-durable-after.json"
    output.write_text(json.dumps(report, indent=2))
    if stage == "verify":
        before = json.loads(saved.read_text())
        changes = [f"{name} ({before[name]['count']} to {data['count']} rows)"
                   for name, data in report.items() if data != before[name]]
        if changes:
            raise ValueError("restoration changed durable data: " + ", ".join(changes))
elif stage == "restart":
    pid = int((work / "fastgentic-demo.pid").read_text())
    command = subprocess.check_output(["ps", "-p", str(pid), "-o", "command="], text=True)
    if "scripts/pr14/demo.py" not in command or str(token) not in command:
        raise ValueError("cannot establish ownership of qualification backend")
    old = token.read_text().strip()
    os.kill(pid, signal.SIGTERM)
    for _ in range(100):
        status = subprocess.run(["ps", "-p", str(pid), "-o", "stat="], text=True, capture_output=True)
        if status.returncode or status.stdout.strip().startswith("Z"):
            break
        time.sleep(0.1)
    else:
        raise TimeoutError("first backend still running")
    token.unlink(missing_ok=True)
    with (work / "restarted-backend.log").open("wb") as log:
        proc = subprocess.Popen([sys.executable, "scripts/pr14/demo.py", "--port", str(port), "--state-dir", work / "state",
                                 "--token-file", token], stdout=log, stderr=log, start_new_session=True)
    (work / "fastgentic-demo.pid").write_text(str(proc.pid))
    for _ in range(120):
        if proc.poll() is not None:
            raise RuntimeError("replacement backend exited")
        if token.exists() and token.read_text().strip():
            break
        time.sleep(0.5)
    else:
        raise TimeoutError("replacement backend startup")
    if old == token.read_text().strip():
        raise ValueError("operator credential did not rotate")
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    try:
        conn.request("POST", "/local-access-token", "{}", {"Authorization": "Bearer " + old, "Content-Type": "application/json"})
        if conn.getresponse().status != 401:
            raise ValueError("previous credential accepted after rotation")
    finally:
        conn.close()
    print("Previous session rejected after backend replacement")
else:
    raise ValueError("unknown recovery stage")
