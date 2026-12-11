"""Assemble a CLI template backed by a private, seeded SQLite store."""
import json
from pathlib import Path
import shutil
import sqlite3


def package(source: Path, template: Path, registry: Path):
    template.mkdir(parents=True)
    for item in source.glob("*.json"):
        shutil.copy2(item, template / item.name)
    shutil.copytree(source / "statements", template / "statements")
    shutil.copytree(registry, template / "registry")
    manifest = template / "registry/sor.extension.json"
    registration = json.loads(manifest.read_bytes())
    registration["permissions"] = ["invoke:sql", "fs:sql", *[
        "sql:" + sql.stem for sql in sorted((template / "statements").glob("*.sql"))
    ]]
    manifest.write_text(json.dumps(registration, indent=2) + "\n")
    with sqlite3.connect(template / "seed.sqlite") as database:
        database.executescript((source / "schema.sql").read_text())
