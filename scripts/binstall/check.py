"""Install a staged, signed release with cargo-binstall and exercise it offline."""
import argparse
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import subprocess
import tempfile
from threading import Thread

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
    for cmd, cwd in [
        (["doctor"], work),
        (["init", "example"], work),
        (["build", "application.json", "-o", "application.wasm"], work / "example"),
    ]:
        subprocess.run([cli, *cmd], cwd=cwd, env=env, check=True, timeout=300)
