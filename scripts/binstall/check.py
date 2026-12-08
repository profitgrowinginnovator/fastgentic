"""Install a staged, signed release with cargo-binstall and exercise it offline."""
import argparse
import json
import sys
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import subprocess
import tempfile
from threading import Thread

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "pr13"))
from acceptance import run, service
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "examples/travel"))
from check_case import check as check_case_store

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("dist", type=Path)
dist = parser.parse_args().dist.resolve()
with tempfile.TemporaryDirectory(prefix="fastgentic-install-") as tmp:
    work = Path(tmp)
    binaries = work / "bin"
    binaries.mkdir()
    handler = partial(SimpleHTTPRequestHandler, directory=str(dist))
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        Thread(target=server.serve_forever, daemon=True).start()
        try:
            subprocess.run([
                "cargo-binstall", "--no-confirm", "--no-track", "--disable-telemetry",
                "--only-signed", "--allow-insecure-http", "--strategies", "crate-meta-data",
                "--manifest-path", dist / "crate/Cargo.toml", "--install-path", binaries,
                "--pkg-url", f"http://127.0.0.1:{server.server_port}/{{ name }}-{{ target }}",
                "fastgentic",
            ], cwd=work, check=True, timeout=120)
        finally:
            server.shutdown()
    env = {**os.environ, "HOME": str(work), "XDG_CACHE_HOME": str(work / "cache")}
    cli = binaries / "fastgentic"
    os.environ.update(env)
    for cmd, cwd in [
        (["doctor"], work),
        (["init", "example", "--example", "travel"], work),
        (["build", "application.json", "-o", "application.wasm"], work / "example"),
    ]:
        subprocess.run([cli, *cmd], cwd=cwd, env=env, check=True, timeout=300)
    project = work / "example"
    run(cli, "test", "application.json", cwd=project)
    run(cli, "export", "application.wasm", "-o", "exported.json", cwd=project)
    run(cli, "build", "exported.json", "-o", "rebuilt.wasm", cwd=project)
    run(cli, "export", "rebuilt.wasm", "-o", "second.json", cwd=project)
    assert (project / "exported.json").read_bytes() == (project / "second.json").read_bytes()
    with service(cli, project, "application.wasm", "--profile", "local"):
        for sample, expected in [("input.json", (145, False)), ("flight.json", (385, True))]:
            receipt = json.loads(run(cli, "invoke", "travel.assess", "--input", sample, cwd=project))
            if receipt["status"] == "runnable":
                receipt = json.loads(run(cli, "resume", receipt["execution"], cwd=project))
            assert receipt["status"] == "completed", receipt
            result = json.loads(receipt["output_json"])
            assert (result["fare_gbp"], result["requires_manager"]) == expected, result
            print(result, flush=True)
    check_case_store(cli, project)
