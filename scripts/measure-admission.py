"""Run fresh-process benchmarks; cap live logical guest memory on the shared development machine."""
import argparse
import hashlib
import json
from pathlib import Path
import os
import platform
import subprocess
import time
root=Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser()
parser.add_argument("--components",type=Path,default=root/"target/pr-06a")
parser.add_argument("--resume-from",type=Path)
args=parser.parse_args()
base=args.components.resolve()
evidence=base/"evidence"
def sysctl(name):
    return subprocess.check_output(["sysctl","-n",name],text=True).strip()
ram=int(sysctl("hw.memsize"))
ceiling=min(ram//16,768<<20)
report=dict(machine=platform.platform(),cpu=sysctl("machdep.cpu.brand_string"),logical_cpus=sysctl("hw.logicalcpu"),
            ram_bytes=ram,logical_test_ceiling=ceiling,rows=[])
profile = "release" if os.environ.get("P3_PROBE_PROFILE") == "release" else "debug"
report["native_profile"] = profile
prior={}
if args.resume_from:
    previous=json.loads((args.resume_from/"evidence/benchmark.json").read_bytes())
    assert previous["machine"]==report["machine"] and previous["ram_bytes"]==ram
    prior={(r["kinds"],r["stores"]):r for r in previous["rows"]}
for n in [1,2,4,8,16,32]:
    folder=base/str(n)
    end=time.monotonic()+900
    while not (folder/"application.resources.json").exists():
        if time.monotonic()>end: raise TimeoutError(f"missing {n}-kind build")
        time.sleep(2)
    data=json.loads((folder/"application.resources.json").read_bytes())
    logical=data["requirements"]["observed_initial"]["linear_bytes"]
    for c in [1,10,50]:
        if (n,c) in prior:
            original=args.resume_from/str(n)/"application.wasm"
            assert hashlib.sha256(original.read_bytes()).hexdigest()==data["sha256"]
            row=prior[n,c]
            assert row["component_sha256"]==data["sha256"]
        elif logical*c>ceiling:
            row=dict(kinds=n,stores=c,skipped="projected live linear bytes exceed test ceiling",
                     projected_bytes=logical*c)
        else:
            p=subprocess.run([root/"target"/profile/"examples/measure-stores",folder,str(c)],
                             capture_output=True,text=True,timeout=480,check=True)
            row=json.loads(p.stdout)
        row["component_sha256"]=data["sha256"]
        report["rows"].append(row)
        (evidence/"benchmark.json").write_text(json.dumps(report,indent=2)+"\n")
        print(n,c,"skipped" if "skipped" in row else "passed",flush=True)
