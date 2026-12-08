"""Single-owner lifecycle controller for a local SQLite deployment."""
import argparse
import copy
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import tempfile
import time
from contextlib import contextmanager


@contextmanager
def exclusive(site):
    site.mkdir(mode=0o700, parents=True, exist_ok=True)
    with (site / "operator.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        yield


def selected(site, release):
    if release == "active":
        release = (site / "active").read_text()
    if not re.fullmatch("[0-9a-f]{64}", release):
        raise ValueError("expected installed release digest")
    path = site / "releases" / release
    if not path.is_dir():
        raise ValueError("unknown release")
    return path


def database(site):
    return sqlite3.connect(
        (site / "state/executions.sqlite").as_uri() + "?mode=ro", uri=True
    )


def compatible(site):
    if (site / "state/executions.sqlite").exists():
        with database(site) as db:
            if db.execute("PRAGMA user_version").fetchone() != (1,):
                raise ValueError("incompatible execution-store schema")


def activate(site, release):
    folder = selected(site, release)
    config = json.loads((folder / "deployment.json").read_bytes())
    store = config["routes"][config["execution_store"]["route"]]
    if not any(
        m.get("guest_path") == "/data"
        and (folder / m["path"]).resolve() == site / "state"
        and not m.get("read_only", True)
        for m in store.get("files", [])
    ):
        raise ValueError("local controller requires the local state mount")
    release = folder.name
    compatible(site)
    (site / "state").mkdir(mode=0o700, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=site, mode="w", delete=False) as pointer:
        pointer.write(release)
        pointer.flush()
        os.fsync(pointer.fileno())
    os.replace(pointer.name, site / "active")


def invoke(folder, action, identity, *args, config=None):
    proc = subprocess.run(
        [
            folder / "fastgentic-host",
            action,
            config or folder / "deployment.json",
            identity,
            *args,
        ],
        timeout=180,
        text=True,
        capture_output=True,
    )
    if proc.returncode:
        raise RuntimeError(proc.stderr.strip())
    return json.loads(proc.stdout)


@contextmanager
def transient_config(active, config):
    resolved = copy.deepcopy(config)
    for route in resolved["routes"].values():
        for entry in [route, *route.get("retained", [])]:
            for key in ("component", "release"):
                entry[key] = str(active / entry[key])
        for grant in route.get("files", []):
            grant["path"] = str(active / grant["path"])
    with tempfile.NamedTemporaryFile(dir=active.parent.parent, mode="w") as tmp:
        json.dump(resolved, tmp)
        tmp.flush()
        yield tmp.name


def operator_request(active, config, request):
    binding = config["execution_store"]
    direct = {
        **config,
        "routes": {binding["route"]: config["routes"][binding["route"]]},
    }
    del direct["execution_store"]
    with transient_config(active, direct) as deploy, tempfile.NamedTemporaryFile(
        mode="w"
    ) as payload:
        json.dump(request, payload)
        payload.flush()
        return invoke(
            active,
            "run",
            binding["identity"],
            binding["route"],
            binding["contract"],
            payload.name,
            config=deploy,
        )


def wake(site, identity, limit=8):
    """One bounded scheduler tick. The host and provider own every transition."""
    if not 1 <= limit <= 32:
        raise ValueError("invalid wake batch size")
    if not (site / "state/executions.sqlite").exists():
        return []
    active = selected(site, "active")
    config = json.loads((active / "deployment.json").read_bytes())
    principal = config["identities"][identity]
    compatible(site)
    with database(site) as db:
        now = int(time.time() * 1000)
        due = db.execute(
            "SELECT 1 FROM timers WHERE tenant=? AND due<=? LIMIT 1",
            (principal["tenant"], now),
        ).fetchone()
        if due:
            reply = operator_request(active, config, dict(op="wake_timers", now=now))
            if reply.get("type") != "ids":
                raise ValueError("invalid timer wake response")
        rows = db.execute(
            """
            SELECT id, record FROM executions WHERE tenant=? AND json_extract(record,'$.actor')=?
            AND (status='Runnable' OR (status='Running' AND json_extract(record,'$.lease_until')<=?))
            ORDER BY rowid LIMIT ?
        """,
            (principal["tenant"], principal["actor"], now, limit),
        ).fetchall()
    results = []
    for execution, raw in rows:
        record = json.loads(raw)
        # The current deployment's identities and trust policy remain authoritative.
        route = config["routes"][record["route"]]
        current = json.loads((active / route["release"]).read_bytes())
        if json.loads(current["manifest"])["sha256"] == record["application_digest"]:
            results.append(invoke(active, "resume", identity, execution))
            continue
        for archived in sorted((site / "releases").iterdir()):
            if not re.fullmatch("[0-9a-f]{64}", archived.name):
                continue
            old = json.loads((archived / "deployment.json").read_bytes())
            old_route = old["routes"].get(record["route"])
            if old_route is None:
                continue
            envelope = json.loads((archived / old_route["release"]).read_bytes())
            if (
                json.loads(envelope["manifest"])["sha256"]
                != record["application_digest"]
            ):
                continue
            # Keep active identities, grants and roots. Only supply the signed old code.
            retained = dict(
                component=str(archived / old_route["component"]),
                release=str(archived / old_route["release"]),
            )
            merged = {
                **config,
                "routes": {
                    **config["routes"],
                    record["route"]: {**route, "retained": [retained]},
                },
            }
            with transient_config(active, merged) as tmp:
                results.append(
                    invoke(active, "resume", identity, execution, config=tmp)
                )
            break
        else:
            raise ValueError("missing pinned application release")
    return results


def fingerprint(tree):
    sha = hashlib.sha256()
    for path in sorted(tree.rglob("*")):
        if path.name == "operator.lock" and path.parent == tree:
            continue
        if path.is_symlink():
            raise ValueError("unexpected symlink in snapshot")
        name = path.relative_to(tree).as_posix().encode()
        sha.update(len(name).to_bytes(4, "big"))
        sha.update(name)
        sha.update((path.stat().st_mode & 0o7777).to_bytes(2, "big"))
        if path.is_file():
            sha.update(b"F")
            with path.open("rb") as file:
                sha.update(hashlib.file_digest(file, "sha256").digest())
        elif path.is_dir():
            sha.update(b"D")
        else:
            raise ValueError("unexpected entry in snapshot")
    return sha.hexdigest()


def snapshot(source, destination, trusted_digest=None):
    if destination.exists() or destination.is_relative_to(source):
        raise ValueError("choose a new destination outside the site")
    compatible(source)
    with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
        tree = Path(tmp) / "snapshot"
        tree.mkdir(mode=0o700)
        for name in ("active", "releases", "state"):
            item = source / name
            if item.is_symlink():
                raise ValueError("unexpected snapshot symlink")
            if item.is_dir():
                shutil.copytree(item, tree / name, symlinks=True)
            else:
                shutil.copy2(item, tree / name)
        pin = fingerprint(tree)
        if trusted_digest is not None and pin != trusted_digest:
            raise ValueError("backup digest mismatch")
        with database(tree) as db:
            if db.execute("PRAGMA integrity_check").fetchall() != [("ok",)]:
                raise ValueError("snapshot failed SQLite integrity check")
        selected(tree, "active")
        tree.rename(destination)
        return pin


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("site", type=Path)
    sub = parser.add_subparsers(dest="action", required=True)
    sub.add_parser("activate").add_argument("release")
    run = sub.add_parser("run")
    for arg in ("release", "identity", "route", "contract", "input"):
        run.add_argument(arg)
    tick = sub.add_parser("wake")
    tick.add_argument("identity")
    tick.add_argument("--limit", type=int, default=8)
    sub.add_parser("backup").add_argument("destination", type=Path)
    restore = sub.add_parser("restore")
    restore.add_argument("destination", type=Path)
    restore.add_argument("trusted_digest")
    args = parser.parse_args()
    site = args.site.resolve()
    with exclusive(site):
        if args.action == "activate":
            activate(site, args.release)
        elif args.action == "run":
            compatible(site)
            print(
                json.dumps(
                    invoke(
                        selected(site, args.release),
                        "run",
                        args.identity,
                        args.route,
                        args.contract,
                        args.input,
                    )
                )
            )
        elif args.action == "wake":
            print(json.dumps(wake(site, args.identity, args.limit)))
        else:
            print(
                json.dumps(
                    snapshot(
                        site,
                        args.destination.resolve(),
                        getattr(args, "trusted_digest", None),
                    )
                )
            )


if __name__ == "__main__":
    main()
