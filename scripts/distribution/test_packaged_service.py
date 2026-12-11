"""CI-only check of the exported installer and local transport on its native platform."""
import json
import os
from pathlib import Path
from queue import Queue
import subprocess
import sys
import tempfile
from threading import Thread

asset = Path(sys.argv[1]).resolve(strict=True)
with tempfile.TemporaryDirectory(prefix="fg-installed-") as directory:
    root = Path(directory)
    project = root / "hello"
    empty = root / "empty-path"
    empty.mkdir()
    env = {**os.environ, "PATH": str(empty), "XDG_CACHE_HOME": str(root / "cache"),
           "LOCALAPPDATA": str(root / "appdata")}

    def cli(*args, cwd):
        result = subprocess.run([asset, *args], cwd=cwd, env=env, check=True,
                                stdout=subprocess.PIPE, timeout=300)
        return json.loads(result.stdout)

    cli("init", project, cwd=root)
    cli("build", "application.json", "-o", "application.wasm", cwd=project)
    server = subprocess.Popen([asset, "run", "application.wasm", "--profile", "local"],
                              cwd=project, env=env, stdout=subprocess.PIPE)
    try:
        ready = Queue(maxsize=1)
        Thread(target=lambda: ready.put(server.stdout.readline()), daemon=True).start()
        line = ready.get(timeout=240)
        if not line or "hello.echo" not in json.loads(line)["capabilities"]:
            raise RuntimeError("signed hello service failed to advertise its capability")
        result = cli("invoke", "hello.echo", "--input", "input.json", cwd=project)
        if result["status"] != "completed" or json.loads(result["output_json"]) != {"message": "hello"}:
            raise RuntimeError("signed local invocation returned an unexpected receipt")
        print("Packaged service started and returned the signed hello result with an empty PATH.")
    finally:
        if server.poll() is None:
            if os.name == "nt":
                # The Windows launcher waits for its CLI child. Clean up the whole test tree.
                stopped = subprocess.run(["taskkill", "/PID", str(server.pid), "/T", "/F"], timeout=20)
                if stopped.returncode and server.poll() is None:
                    stopped.check_returncode()
            else:
                server.terminate()
        server.wait(timeout=30)
