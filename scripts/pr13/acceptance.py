"""Exercise an extracted release using only public commands and project files."""
import argparse
import contextlib
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tarfile
import tempfile
import time


def run(cli, *args, cwd, fail=False):
    start = time.monotonic()
    result = subprocess.run(
        [cli, *args], cwd=cwd, text=True, capture_output=True, timeout=600
    )
    print(
        " ".join(str(a) for a in args),
        result.returncode,
        round(time.monotonic() - start, 3),
        flush=True,
    )
    if fail:
        assert result.returncode != 0, (args, result.stdout)
        return result.stderr
    if result.returncode:
        raise RuntimeError(result.stderr)
    return result.stdout


@contextlib.contextmanager
def service(cli, cwd, artifact, *options):
    with tempfile.TemporaryFile() as log:
        worker = subprocess.Popen(
            [cli, "run", artifact, *options], cwd=cwd, stdout=log, stderr=log
        )
        try:
            until = time.monotonic() + 300
            while not (cwd / ".fastgentic/service.sock").is_socket():
                if worker.poll() is not None:
                    log.seek(0)
                    raise RuntimeError(log.read().decode())
                if time.monotonic() > until:
                    raise TimeoutError("service startup")
                time.sleep(0.25)
            yield
        finally:
            worker.terminate()
            try:
                worker.wait(timeout=30)
            except subprocess.TimeoutExpired:
                worker.kill()
                worker.wait(timeout=10)
        assert worker.returncode == 0, worker.returncode


def quickstart(cli, work):
    tic = time.monotonic()
    root = work / "hello"
    run(cli, "--version", cwd=work)
    run(cli, "--help", cwd=work)
    run(cli, "init", "hello", cwd=work)
    run(cli, "init", "hello", cwd=work, fail=True)
    for source in ("application", "infrastructure"):
        run(cli, "validate", source + ".json", cwd=root)
        run(cli, "build", source + ".json", "-o", source + ".wasm", cwd=root)
        assert json.loads(run(cli, "inspect", source + ".wasm", cwd=root))["verified"]
    run(cli, "export", "application.wasm", "-o", "exported.json", cwd=root)
    run(cli, "build", "exported.json", "-o", "rebuilt.wasm", cwd=root)
    run(cli, "export", "rebuilt.wasm", "-o", "second.json", cwd=root)
    assert (root / "exported.json").read_bytes() == (root / "second.json").read_bytes()
    run(cli, "test", "application.json", cwd=root)
    with service(cli, root, "application.wasm", "--profile", "local"):
        result = json.loads(
            run(cli, "invoke", "hello.echo", "--input", "input.json", cwd=root)
        )
        assert json.loads(result["output_json"]) == {"message": "hello"}
        print("invocation", result, flush=True)
    # Persist one real cross-capability effect, stop the worker, then finish the flow.
    import copy

    app = json.loads((root / "application.json").read_bytes())
    app["capabilities"]["validate"] = copy.deepcopy(app["capabilities"]["echo"])
    echo = app["capabilities"]["echo"]
    echo["permissions"] = ["invoke:validate"]
    echo["config"]["steps"].insert(
        0,
        {
            "op": "call",
            "target": "validate",
            "contract": "hello.validate@1",
            "input": {"message": "message"},
            "output": {"message": "message"},
        },
    )
    cfg = json.loads((root / "fastgentic.json").read_bytes())
    cfg["scopes"].append("invoke:validate")
    (root / "fastgentic.json").write_text(json.dumps(cfg))
    (root / "checkpoint.json").write_text(json.dumps(app))
    run(cli, "build", "checkpoint.json", "-o", "checkpoint.wasm", cwd=root)
    with service(cli, root, "checkpoint.wasm"):
        waiting = json.loads(
            run(cli, "invoke", "hello.echo", "--input", "input.json", cwd=root)
        )
        assert waiting["status"] == "runnable", waiting
    with service(cli, root, "checkpoint.wasm"):
        restored = json.loads(run(cli, "resume", waiting["execution"], cwd=root))
        assert restored["status"] == "completed" and json.loads(
            restored["output_json"]
        ) == {"message": "hello"}
    with sqlite3.connect(root / ".fastgentic/state/executions.sqlite") as db:
        assert db.execute("select count(*) from executions").fetchone() == (2,)
        assert db.execute(
            "select count(*) from effects where execution=? and state='receipt'",
            (waiting["execution"],),
        ).fetchone() == (1,)
    run(cli, "package", "application.wasm", "--target", "oci", cwd=root)
    assert (root / "release.oci/index.json").is_file()
    original = json.loads((root / "application.json").read_bytes())
    original["tests"]["echo"]["expected"] = {}
    (root / "bad-test.json").write_text(json.dumps(original))
    run(cli, "test", "bad-test.json", cwd=root, fail=True)
    original["capabilities"]["echo"]["kind"] = "absent"
    (root / "invalid.json").write_text(json.dumps(original))
    run(cli, "validate", "invalid.json", cwd=root, fail=True)
    release = root / "application.release.json"
    sig = json.loads(release.read_bytes())
    sig["signature"] = "00" * 64
    release.write_text(json.dumps(sig))
    run(cli, "inspect", "application.wasm", cwd=root, fail=True)
    print(
        "quickstart and negative controls seconds",
        round(time.monotonic() - tic, 3),
        flush=True,
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("archive", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="fg13-") as scratch:
        work = Path(scratch)
        with tarfile.open(args.archive) as f:
            f.extractall(work, filter="data")
        cli = next(work.glob("*/bin/fastgentic"))
        assert [p.name for p in cli.parent.iterdir()] == ["fastgentic"]
        quickstart(cli, work)
