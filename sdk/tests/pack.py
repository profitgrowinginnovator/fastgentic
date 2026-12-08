"""Pack twice, verify reproducibility and compile clean consumers using the actual tarballs."""
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

sdk = Path(__file__).resolve().parents[1]
out = sdk.parent / "target/pr-14/packages"
out.mkdir(parents=True, exist_ok=True)


def run(*args, cwd):
    subprocess.run(args, cwd=cwd, check=True, timeout=180)


archives = {}
for pkg in ("client", "react", "react-native"):
    path = sdk / "packages" / pkg
    digest = None
    for _ in range(2):
        result = json.loads(
            subprocess.check_output(
                [
                    "npm",
                    "pack",
                    "--offline",
                    "--ignore-scripts",
                    "--json",
                    "--pack-destination",
                    out,
                ],
                cwd=path,
                timeout=45,
            )
        )
        result = result[0] if isinstance(result, list) else result["@fastgentic/" + pkg]
        assert all("tsbuildinfo" not in f["path"] for f in result["files"])
        assert "LICENSE" in {f["path"] for f in result["files"]}
        assert (path / "LICENSE").read_bytes() == (sdk.parent / "LICENSE").read_bytes()
        archive = out / result["filename"]
        actual = hashlib.sha256(archive.read_bytes()).hexdigest()
        if digest:
            assert actual == digest
        digest = actual
    archives[pkg] = archive
    print(pkg, digest, archive.stat().st_size, flush=True)
for name in archives:
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        (work / "package.json").write_text('{"private":true,"type":"module"}')
        needed = (
            ["client"]
            if name == "client"
            else ["client", "react"]
            if name == "react"
            else list(archives)
        )
        run(
            "npm",
            "install",
            "--prefer-offline",
            "--ignore-scripts",
            "--no-audit",
            *[archives[k] for k in needed],
            cwd=work,
        )
        if name == "client":
            assert not (work / "node_modules/react").exists()
            fragment = "FastgenticClient"
        else:
            fragment = "FastgenticAssistant"
        (work / "index.mts").write_text(
            f'import {{ {fragment} }} from "@fastgentic/{name}";\nexport const installed = {fragment};\n'
        )
        run(
            sdk / "node_modules/.bin/tsc",
            "--strict",
            "--skipLibCheck",
            "--noEmit",
            "--lib",
            "es2022,dom",
            "--module",
            "nodenext",
            "index.mts",
            cwd=work,
        )
        if name != "react-native":
            run(
                "node",
                "--input-type=module",
                "-e",
                f'import {{ {fragment} }} from "@fastgentic/{name}"; if(typeof {fragment}!=="function")process.exit(1)',
                cwd=work,
            )
        print("clean consumer", name, flush=True)
