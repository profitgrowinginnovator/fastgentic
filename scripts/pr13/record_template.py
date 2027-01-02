"""Assemble a CLI template backed by a private, seeded SQLite store."""
import json
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile


def package(source: Path, template: Path, registry: Path):
    template.mkdir(parents=True)
    for item in source.glob("*.json"):
        shutil.copy2(item, template / item.name)
    with tempfile.TemporaryDirectory() as work:
        inputs = source
        if (source / "record-plan.json").is_file():
            inputs = Path(work)
            subprocess.run(["node", Path(__file__).with_name("stage-record-template.mjs"),
                            source, inputs], check=True, timeout=60)
        shutil.copytree(inputs / "statements", template / "statements")
        schema = (inputs / "schema.sql").read_text()
    shutil.copytree(registry, template / "registry")
    manifest = template / "registry/sor.extension.json"
    registration = json.loads(manifest.read_bytes())
    registration["permissions"] = ["invoke:sql", "fs:sql", *[
        "sql:" + sql.stem for sql in sorted((template / "statements").glob("*.sql"))
    ]]
    manifest.write_text(json.dumps(registration, indent=2) + "\n")
    with sqlite3.connect(template / "seed.sqlite") as database:
        database.executescript(schema)
