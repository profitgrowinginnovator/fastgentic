"""Run the corrective gate serially. Loopback, hardware counters and the pinned toolchain are required."""
from pathlib import Path
import json
import argparse
import os
import subprocess
import sys
import time

ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/"target/pr-06a-qualified"
OUT.mkdir(parents=True,exist_ok=True)
EVIDENCE=OUT/"evidence"
EVIDENCE.mkdir(exist_ok=True)
PYTHON=sys.executable
CARGO=[PYTHON,"scripts/cargo-v4.py"]
commands=[]
previous=[]
def run(name,args,timeout=2400,**kwargs):
    if previous:
        record = previous.pop(0)
        if record["name"] != name or record["command"] != list(map(str,args)) or record["exit"] != 0:
            raise ValueError("saved command cannot be resumed: " + name)
        if not (EVIDENCE/(name+".log")).is_file():
            raise ValueError("missing recorded command output: " + name)
        commands.append(record)
        print(name, "previous exit 0", flush=True)
        return
    start=time.monotonic()
    with (EVIDENCE/(name+".log")).open("w") as log:
        r=subprocess.run(args,cwd=ROOT,stdout=log,stderr=subprocess.STDOUT,timeout=timeout,**kwargs)
    commands.append(dict(name=name,command=list(map(str,args)),exit=r.returncode,seconds=time.monotonic()-start))
    (EVIDENCE/"commands.json").write_text(json.dumps(commands,indent=2)+"\n")
    print(name,r.returncode,flush=True)
    r.check_returncode()

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--resume-from", help="reuse verified earlier command records from this run")
    args=parser.parse_args()
    if args.resume_from:
        saved=json.loads((EVIDENCE/"commands.json").read_bytes())
        names=[r["name"] for r in saved]
        previous.extend(saved[:names.index(args.resume_from)])
    dev=Path(os.environ.get("P3_DEV_ROOT","/private/tmp/fastgentic-p3-qualification"))
    run("pr01",[PYTHON,"scripts/probe-p3.py"],env=dict(os.environ,P3_ADVISORY_DB=str(dev/"advisory-db")))
    for number in ["02","03","04","05","06"]:
        run("pr"+number,[PYTHON,f"scripts/verify-pr{number}.py"])
    test_profile = ["--release"] if os.environ.get("P3_PROBE_PROFILE") == "release" else []
    run("security",CARGO+["test",*test_profile,"-p","fastgentic-kernel","--test","resource_admission","--test","resource_growth","--locked","--offline","--","--nocapture"])
    run("scalability-build",[PYTHON,"scripts/build-scale-fixtures.py","--output",OUT])
    run("registry-budget",[PYTHON,"scripts/probe-registry-budget.py",OUT])
    run("expanded-instance-probe",[PYTHON,"scripts/probe-component-counts.py",OUT])
    run("signed-instance-admission",[PYTHON,"scripts/probe-signed-instance-limits.py",OUT])
    run("bench-build",CARGO+["build",*test_profile,"-p","fastgentic-compiler","--example","measure-stores","--locked","--offline"])
    run("measurements",[PYTHON,"scripts/measure-admission.py","--components",OUT],timeout=3600)
    print("All PR-06A qualification commands passed.")

if __name__=="__main__":
    main()
