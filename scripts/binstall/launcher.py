"""Install the embedded Fastgentic release into a private, content-addressed cache."""
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import stat
import sys
import tarfile
import tempfile
import urllib.request
import zipfile


def unpack(source, stage, spec):
    archive = stage / "payload.tgz"
    if source.getinfo("payload.tgz").file_size != spec["size"]:
        raise ValueError("invalid release length")
    with source.open("payload.tgz") as reader, archive.open("xb") as writer:
        shutil.copyfileobj(reader, writer)
    with archive.open("rb") as reader:
        if hashlib.file_digest(reader, "sha256").hexdigest() != spec["sha256"]:
            raise ValueError("embedded release checksum mismatch")
    with tarfile.open(archive, "r:gz") as tar:
        for entry in tar:
            parts = Path(entry.name).parts
            if not parts or parts[0] != spec["root"] or ".." in parts:
                raise ValueError("invalid release path")
            path = stage.joinpath(*parts)
            if entry.isdir():
                path.mkdir(parents=True, exist_ok=True)
            elif entry.isfile():
                path.parent.mkdir(parents=True, exist_ok=True)
                with tar.extractfile(entry) as reader, path.open("xb") as writer:
                    shutil.copyfileobj(reader, writer)
                path.chmod(0o700 if entry.mode & 0o111 else 0o600)
            else:
                raise ValueError("unsupported release entry")
    release = stage / spec["root"]
    if not os.access(release / "bin/fastgentic", os.X_OK):
        raise ValueError("missing executable in release")
    return release


def launch(spec, args, embedded=None):
    if sys.version_info < (3, 11):
        raise ValueError("install Python 3.11 or later and retry")
    cache_home = Path(os.environ.get("XDG_CACHE_HOME", ""))
    if not cache_home.is_absolute():
        cache_home = Path.home() / ".cache"
    cache = cache_home / "fastgentic"
    cache.mkdir(mode=0o700, parents=True, exist_ok=True)
    info = cache.lstat()
    if not stat.S_ISDIR(info.st_mode) or info.st_uid != os.getuid() or info.st_mode & 0o077:
        raise ValueError(f"select a private XDG_CACHE_HOME or secure {cache} with mode 0700")
    dest = cache / spec["sha256"]
    if not dest.is_dir():
        with (cache / ".install.lock").open("a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            if not dest.is_dir():
                with tempfile.TemporaryDirectory(dir=cache) as tmp:
                    stage = Path(tmp)
                    bundle = embedded
                    if bundle is None:
                        # Source installs read only the pinned payload from the release asset.
                        bundle = stage / "download"
                        with urllib.request.urlopen(spec["url"], timeout=60) as r, bundle.open("xb") as f:
                            remaining = spec["size"] + 1024 * 1024
                            while chunk := r.read(min(65536, remaining + 1)):
                                remaining -= len(chunk)
                                if remaining < 0:
                                    raise ValueError("release download exceeds its expected size")
                                f.write(chunk)
                    with zipfile.ZipFile(bundle) as source:
                        unpack(source, stage, spec).rename(dest)
    exe = dest / "bin/fastgentic"
    os.execv(exe, [str(exe), *args])


def main(spec, args, embedded=None):
    try:
        launch(spec, args, embedded)
    except (OSError, ValueError, zipfile.BadZipFile, tarfile.TarError, KeyError) as exc:
        sys.exit(f"fastgentic: cannot start the release: {exc}")
