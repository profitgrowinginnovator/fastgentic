"""Run the synthetic case with a digest-pinned, isolated loopback Ollama service."""
import json
import os
from pathlib import Path
import runpy
import socket
import subprocess
import tempfile
import time
from urllib.request import ProxyHandler, build_opener

from durable_review import exercise, root, out

address = "127.0.0.1:49273"


def main(exercise_case=exercise, address=address, startup_seconds=30, keep_alive="5m"):
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        work = Path(tmp)
        cache = work / "models"
        runpy.run_path(str(root / "scripts/probe-invoice-model.py"))["isolate_cache"](
            cache,
            Path("manifests/registry.ollama.ai/library/gemma3/latest"),
            "a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a",
        )
        with socket.socket() as check:
            check.bind(("127.0.0.1", int(address.split(":")[1])))
        env = dict(
            os.environ,
            OLLAMA_HOST=address,
            OLLAMA_MODELS=str(cache),
            OLLAMA_NO_CLOUD="1",
            OLLAMA_NOPRUNE="1",
            OLLAMA_NUM_PARALLEL="1",
            OLLAMA_KEEP_ALIVE=keep_alive,
        )
        with (out / "research-model.log").open("w") as log:
            server = subprocess.Popen(
                ["ollama", "serve"], env=env, stdout=log, stderr=log
            )
            try:
                client = build_opener(ProxyHandler({}))
                startup_deadline = time.monotonic() + startup_seconds
                while time.monotonic() < startup_deadline:
                    if server.poll() is not None:
                        raise RuntimeError("local model server exited")
                    try:
                        with client.open(
                            "http://" + address + "/api/version", timeout=1
                        ) as response:
                            print(json.load(response), flush=True)
                        break
                    except OSError:
                        time.sleep(0.25)
                else:
                    raise TimeoutError("model startup")
                exercise_case(work)
            finally:
                server.terminate()
                try:
                    server.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    server.kill()
                    server.wait(timeout=5)


if __name__ == "__main__":
    main()
