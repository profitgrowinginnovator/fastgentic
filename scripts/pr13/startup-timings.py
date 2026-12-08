"""Measure separate local release phases, including restart of an already built project."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import tarfile
import tempfile
from time import monotonic
from acceptance import run, service

archive = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(dir="/tmp", prefix="fg-timing-") as directory:
    work = Path(directory)
    start = monotonic()
    with archive.open("rb") as f:
        digest = hashlib.file_digest(f, "sha256").hexdigest()
    if digest != archive.with_suffix(".sha256").read_text().split()[0]:
        raise SystemExit("release checksum mismatch")
    with tarfile.open(archive) as package:
        package.extractall(work, filter="data")
    cli, = work.glob("*/bin/fastgentic")
    print("verify and extract seconds", round(monotonic()-start,3), flush=True)
    tools = work / "tools"
    tools.mkdir()
    for name in ("openssl", "python3"):
        (tools / name).symlink_to(shutil.which(name))
    os.environ.clear()
    os.environ.update(HOME=directory, PATH=str(tools), LANG="C", TMPDIR="/tmp")
    run(cli, "init", "hello", cwd=work)
    site = work / "hello"
    for name in ("application","infrastructure"):
        run(cli, "build", name+".json", "-o", name+".wasm", cwd=site)
    for iteration in range(2):
        start = monotonic()
        with service(cli, site, "application.wasm", "--profile", "local"):
            print("service socket ready", iteration+1, "seconds", round(monotonic()-start,3), flush=True)
            result = json.loads(run(cli,"invoke","hello.echo","--input","input.json",cwd=site))
            assert result["status"] == "completed" and json.loads(result["output_json"]) == {"message":"hello"}
