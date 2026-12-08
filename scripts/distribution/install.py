"""Install a verified, embedded archive into the user's private cache."""
import hashlib
import os
from pathlib import Path
import shutil
import stat
import sys
import tarfile
import tempfile

if sys.version_info < (3, 11):
    sys.exit("Fastgentic requires Python 3.11 or newer.")
digest = sys.argv[1]
if os.name == "nt":
    cache = Path(os.environ["LOCALAPPDATA"]) / "Fastgentic" / "Cache"
else:
    base = Path(os.getenv("XDG_CACHE_HOME", ""))
    cache = (base if base.is_absolute() else Path.home() / ".cache") / "fastgentic"
cache.mkdir(parents=True, exist_ok=True, mode=0o700)
info = cache.lstat()
if not stat.S_ISDIR(info.st_mode) or (os.name != "nt" and
        (info.st_uid != os.getuid() or info.st_mode & 0o077)):
    sys.exit("Fastgentic requires a private cache directory.")
dest = cache / digest
cli = dest / "bin" / ("fastgentic.exe" if os.name == "nt" else "fastgentic")
if not cli.is_file():
    with tempfile.TemporaryDirectory(dir=cache) as tmp:
        stage = Path(tmp)
        archive = stage / "payload.tgz"
        with archive.open("xb") as out:
            shutil.copyfileobj(sys.stdin.buffer, out)
        with archive.open("rb") as src:
            if hashlib.file_digest(src, "sha256").hexdigest() != digest:
                sys.exit("Fastgentic embedded payload failed checksum verification.")
        tree = stage / "release"
        with tarfile.open(archive, "r:gz") as tar:
            for entry in tar:
                if not (entry.isdir() or entry.isfile()):
                    sys.exit("Unexpected release archive entry.")
                # Resolve each member under a fresh, private directory. Never
                # materialize links or reuse an already extracted file.
                member = Path(entry.name)
                path = (tree / member).resolve()
                if member.anchor or not path.is_relative_to(tree.resolve()):
                    sys.exit("Release archive path escapes its root.")
                if entry.isdir():
                    path.mkdir(mode=0o700, parents=True, exist_ok=True)
                else:
                    path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
                    with tar.extractfile(entry) as src, path.open("xb") as out:
                        shutil.copyfileobj(src, out)
                    path.chmod(0o700 if entry.mode & 0o111 else 0o600)
        try:
            tree.rename(dest)
        except OSError:
            if not cli.is_file():
                raise
sys.stdout.buffer.write(str(cli).encode("utf-8"))
