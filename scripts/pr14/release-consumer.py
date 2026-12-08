"""Exercise the extracted CLI and SDK kit with an empty HOME and limited PATH."""
import argparse
import hashlib
import os
from pathlib import Path
import selectors
import shutil
import signal
import subprocess
import tarfile
import tempfile
from urllib.request import urlopen

parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("kit", type=Path)
args = parser.parse_args()
with tempfile.TemporaryDirectory(prefix="fg-release-", dir="/tmp") as directory:
    work = Path(directory)
    for archive in (args.cli, args.kit):
        with archive.open("rb") as f:
            print(
                archive.name, hashlib.file_digest(f, "sha256").hexdigest(), flush=True
            )
        with tarfile.open(archive) as contents:
            contents.extractall(work, filter="data")
    (cli,) = work.glob("*/bin/fastgentic")
    tools = work / "tools"
    tools.mkdir()
    for name in ("node", "npm", "python3", "openssl", "sh"):
        binary = shutil.which(name)
        if not binary:
            raise SystemExit(f"Install the documented prerequisite {name} and retry")
        (tools / name).symlink_to(Path(binary).resolve())
    env = dict(
        HOME=directory,
        PATH=os.pathsep.join([str(cli.parent), str(tools)]),
        TMPDIR="/tmp",
        LANG="C",
        NPM_CONFIG_AUDIT="false",
        NPM_CONFIG_FUND="false",
    )

    def run(*cmd, cwd=work, timeout=240, extra=None):
        subprocess.run(
            cmd, check=True, cwd=cwd, env={**env, **(extra or {})}, timeout=timeout
        )

    run("fastgentic", "--version")
    for target, project in (("react", "my-web"), ("react-native", "my-mobile")):
        run(
            "fastgentic",
            "sdk",
            "init",
            project,
            "--target",
            target,
            "--packages",
            "fastgentic-sdk/packages",
        )
        run("npm", "install", "--ignore-scripts", cwd=work / project)
        if target == "react":
            run("npm", "run", "build", cwd=work / project)
    for assets in ([], ["--web-assets", "my-web"]):
        server = subprocess.Popen(
            [
                "python3",
                "fastgentic-sdk/start.py",
                "--port",
                "0",
                "--token-file",
                "demo-token",
                *assets,
            ],
            cwd=work,
            env=env,
            stdout=subprocess.PIPE,
            text=True,
        )
        try:
            with selectors.DefaultSelector() as sel:
                sel.register(server.stdout, selectors.EVENT_READ)
                if not sel.select(timeout=90):
                    raise TimeoutError("SDK demo startup")
                endpoint = server.stdout.readline().strip()
            assert endpoint.startswith("http://127.0.0.1:")
            with urlopen(endpoint + "/app.js", timeout=10) as response:
                assert len(response.read()) > 10000
            output = subprocess.check_output(
                ["node", "fastgentic-sdk/headless.mjs", "edge-a"],
                cwd=work,
                env={
                    **env,
                    "FASTGENTIC_ENDPOINT": endpoint,
                    "FASTGENTIC_TOKEN_FILE": "demo-token",
                },
                timeout=150,
                text=True,
            )
            assert "field-tech" in output and "edge-a" in output, output
            print("signed assistant returned field-tech for edge-a", assets, flush=True)
        finally:
            if server.poll() is None:
                server.send_signal(signal.SIGINT)
            try:
                server.wait(timeout=30)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait(timeout=10)
        assert server.returncode == 0 and not (work / "demo-token").exists()
