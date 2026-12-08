"""Run the edge-a incident with the public CLI and the local network reference profile."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "scripts/pr12"))
sys.path.insert(0, str(root / "scripts/pr13"))
from acceptance import run, service
from executions import incident
from fixture import Site, out, write

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("directory", type=Path, help="new project directory")
project = parser.parse_args().directory.resolve()
cli = shutil.which("fastgentic")
if not cli:
    parser.error("install the Fastgentic CLI and put it on PATH")
for required in (out / "infrastructure.wasm", out / "application/application.wasm",
                 root / "target/pr-08/venv/bin/python"):
    if not required.exists():
        parser.error(f"missing {required.name}. Follow the network prerequisites in examples/README.md")
if not shutil.which("ollama"):
    parser.error("install Ollama and prepare the network example model caches")


def start_incident(cfg):
    print("Starting network.incident for edge-a", flush=True)
    shutil.copyfile(cfg, project / "deployment.json")
    with service(cli, project, "application.wasm", "--deployment", cfg, "--identity", "noc"):
        result = json.loads(run(cli, "invoke", "network.incident", "--input", "input.json", cwd=project))
    print(f"Execution {result['execution']} reached {result['status']}", flush=True)
    return result


subprocess.run([cli, "init", project], check=True, timeout=60)
work = project / ".fastgentic/fixture"
work.mkdir()
site = Site(work)
(project / "application.wasm").symlink_to(site.deploy["routes"]["incident"]["component"])
write(project / "input.json", {"node": "edge-a"})
settings = project / "fastgentic.json"
config = json.loads(settings.read_bytes())
config["public"] = {"network.incident": "incident"}
write(settings, config)
with tempfile.TemporaryDirectory(prefix="fastgentic-models-") as models:
    incident(site, invoke=start_incident, model_directory=Path(models))
