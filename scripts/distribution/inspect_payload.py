"""Build-time release gate. Inspect an unpacked tar payload or a docker-save image archive."""
import argparse
import ast
import gzip
import io
import json
import mmap
from pathlib import PurePosixPath
import re
import tarfile
import zipfile

NAME = re.compile(r"^(?:libpython.*|python(?:w|[0-9.]+)?(?:\.exe|\.dll)?|pypy.*|site-packages|dist-packages|__pycache__)$", re.I)
SHEBANG = re.compile(rb"^\#![^\r\n]{0,240}\b(?:python(?:w|[0-9.]+)?|pypy[0-9.]*)\b", re.I)
ABI = (b"Py_Initialize\0", b"Py_Main\0", b"PyRun_SimpleString\0", b"Py_InitializeFromConfig\0")


def member(name, data, depth=0):
    path = PurePosixPath(name.replace("\\", "/"))
    if any(NAME.fullmatch(p) for p in path.parts) or path.suffix.lower() in {".py", ".pyc", ".pyo", ".pyw", ".whl", ".pyd", ".pyz"}:
        raise ValueError(f"Python package or file: {name}")
    if len(data) >= 16 and data[2:4] == b"\r\n" and 3300 <= int.from_bytes(data[:2], "little") < 4000 and int.from_bytes(data[4:8], "little") in (0, 1, 3):
        raise ValueError(f"Python bytecode header: {name}")
    if SHEBANG.search(data[:256]) or any(marker in data for marker in ABI):
        raise ValueError(f"Python executable content: {name}")
    if len(data) <= 2**20 and b"\0" not in data:
        try:
            tree = ast.parse(data)
        except (SyntaxError, ValueError, UnicodeError):
            pass
        else:
            if any(isinstance(node, (ast.Import, ast.ImportFrom, ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)) for node in ast.walk(tree)):
                raise ValueError(f"Python source content: {name}")
    if data.startswith((b'PK\x03\x04', b'\x1f\x8b')) or data[257:262] == b'ustar':
        if depth >= 6:
            raise ValueError("nested archive exceeds inspection depth")
        if data.startswith(b'PK'):
            with zipfile.ZipFile(io.BytesIO(data)) as z:
                for entry in z.infolist():
                    if entry.file_size > 512 << 20:
                        raise ValueError("oversized nested member")
                    member(entry.filename, z.read(entry), depth + 1)
        elif data.startswith(b'\x1f\x8b'):
            with gzip.GzipFile(fileobj=io.BytesIO(data)) as compressed:
                content = compressed.read((512 << 20) + 1)
            if len(content) > 512 << 20:
                raise ValueError("oversized compressed member")
            member(name.removesuffix(".gz") + ".unpacked", content, depth + 1)
        else:
            with tarfile.open(fileobj=io.BytesIO(data)) as nested:
                inspect(nested, depth + 1)


def inspect(archive, depth=0):
    for entry in archive:
        if entry.size > 512 << 20:
            raise ValueError("oversized archive member")
        member(entry.name, archive.extractfile(entry).read() if entry.isfile() else b"", depth)
        if entry.issym() or entry.islnk():
            member(entry.linkname, b"", depth)


def image(archive):
    manifest = json.load(archive.extractfile("manifest.json"))
    if not manifest:
        raise ValueError("empty image archive")
    for item in manifest:
        config = json.load(archive.extractfile(item["Config"]))["config"]
        for arg in (config.get("Entrypoint") or []) + (config.get("Cmd") or []):
            if re.search(r"\b(?:python[0-9.]*|pypy[0-9.]*)\b", arg):
                raise ValueError("Python image command")
        if not item["Layers"]:
            raise ValueError("image contains no filesystem layers")
        for layer in item["Layers"]:
            with tarfile.open(fileobj=archive.extractfile(layer), mode="r|*") as contents:
                inspect(contents)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["archive", "image"])
    parser.add_argument("file")
    parser.add_argument("--embedded-in", help="also verify that the exact inspected archive is embedded in this native asset")
    args = parser.parse_args()
    if args.embedded_in:
        with open(args.file, "rb") as payload, open(args.embedded_in, "rb") as asset:
            with mmap.mmap(payload.fileno(), 0, access=mmap.ACCESS_READ) as src, mmap.mmap(asset.fileno(), 0, access=mmap.ACCESS_READ) as exe:
                if exe.find(src) < 0:
                    raise ValueError("native installer differs from the inspected release payload")
    with tarfile.open(args.file) as source:
        (image if args.mode == "image" else inspect)(source)
    print("Inspected " + args.mode + " successfully")
