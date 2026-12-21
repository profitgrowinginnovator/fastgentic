"""Verify public help, documentation links and the literal README quickstart."""
import argparse
import contextlib
import json
import os
from pathlib import Path
import re
import shlex
import subprocess
import tempfile
import time
from acceptance import run, service

root = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path, nargs="?")
parser.add_argument("--source-only", action="store_true")
parser.add_argument("--generate", action="store_true")
args = parser.parse_args()
if args.source_only and (args.cli or args.generate):
    parser.error("--source-only cannot be combined with a CLI or --generate")
if not args.source_only and not args.cli:
    parser.error("supply the packaged CLI or --source-only")


def check_sources():
    pages = [
        root / "README.md",
        root / "CONTRIBUTING.md",
        root / "examples/README.md",
        root / "examples/workers/README.md",
        root / "docs/demos/getting-started.md",
        *root.glob("docs/*.md"),
        *root.glob("docs/deploy/*.md"),
        *root.glob("docs/sdk/*.md"),
    ]
    for page in pages:
        for link in re.findall(r"\]\(([^)\s]+)\)", page.read_text()):
            if "://" in link or link.startswith("#"):
                continue
            if not (page.parent / link.split("#")[0]).exists():
                raise ValueError(f"{page}: missing {link}")
    readme = (root / "README.md").read_text()
    install = readme.split("## Install Fastgentic\n", 1)[1].split("\n## ", 1)[0]
    if re.findall(r"```sh\n(.*?)\n```", install, re.S) != ["cargo binstall fastgentic"]:
        raise ValueError("Keep the README install and upgrade command unpinned")

    # Keep every published website discoverable as a matching prepare/run pair.
    demos = {path.parent.name for path in root.glob("examples/*/demo.json")}
    pairs = re.findall(
        r"```sh\nfastgentic demo prepare github:profitgrowinginnovator/fastgentic@"
        r"v[0-9]+\.[0-9]+\.[0-9]+:examples/([a-z-]+)/demo.json\nfastgentic demo run \1\n```",
        readme,
    )
    if sorted(pairs) != sorted(demos):
        raise ValueError(f"README demo pairs {pairs} differ from manifests {sorted(demos)}")


    def contains_excerpt(value, excerpt):
        if isinstance(value, dict):
            if all(key in value and value[key] == item for key, item in excerpt.items()):
                return True
            return any(contains_excerpt(child, excerpt) for child in value.values())
        return isinstance(value, list) and any(contains_excerpt(child, excerpt) for child in value)


    guide = (root / "docs/application-blueprint.md").read_text()
    for page in (readme, guide):
        sources = [
            root / link.removeprefix("../")
            for link in re.findall(r"\]\(([^)]+\.json)\)", page)
            if "://" not in link
        ]
        for block in re.findall(r"```json\n(.*?)\n```", page, re.S):
            excerpt = json.loads(block)
            if not any(contains_excerpt(json.loads(path.read_text()), excerpt) for path in sources):
                raise ValueError(f"JSON excerpt differs from linked definitions: {block}")
    return readme


if not args.generate:
    readme = check_sources()
if args.source_only:
    raise SystemExit(0)
cli = args.cli.resolve()


def help_text(*cmd):
    text = subprocess.check_output([cli, *cmd, "--help"], text=True, timeout=20)
    return "\n".join(line.rstrip() for line in text.strip().splitlines())


top = help_text()
commands = re.findall(
    r"^  ([a-z-]+) +\S", top.split("Commands:\n")[1].split("Options:")[0], re.M
)
intro = """# Fastgentic command reference

Commands return 0 on success, 1 on operational failure and 2 for invalid CLI syntax. Diagnostics go to stderr. Use JSON output for automation. The local environment is the default. For cloud project, region and service, command-line flags override FASTGENTIC_PROJECT, FASTGENTIC_REGION and FASTGENTIC_SERVICE, then the gcp object in fastgentic.json. Each cloud operation requires an explicit destination. Signing and trust are project settings. See the [local walkthrough](getting-started.md) and [operator configuration](deploy/gcp-cloud-run.md).

This reference follows the CLI built from this source tree. For an installed release, run `fastgentic --help` or `fastgentic COMMAND --help`. See [configuration and secrets](configuration-and-secrets.md) for scope, precedence and migration.
"""
parts = [intro, "\n```text\n" + top + "\n```\n"]
for cmd in commands:
    if cmd != "help":
        parts.append("\n## " + cmd + "\n\n```text\n" + help_text(cmd) + "\n```\n")
for subcommand in ("init", "serve"):
    parts.append(f"\n## sdk {subcommand}\n\n```text\n" + help_text("sdk",subcommand) + "\n```\n")
doc = root / "docs/cli.md"
if args.generate:
    doc.write_text("".join(parts))
    raise SystemExit(0)
if doc.read_text() != "".join(parts):
    raise ValueError("docs/cli.md differs from installed CLI help")
hello = readme.split("<!-- hello-start -->", 1)[1].split("<!-- hello-end -->", 1)[0]
blocks = re.findall(r"```sh\n(.*?)\n```", hello, re.S)
with tempfile.TemporaryDirectory(
    prefix="fgdocs-", dir="/tmp"
) as tmp, contextlib.ExitStack() as stack:
    work = Path(tmp)
    env_bin = work / "tools"
    env_bin.mkdir()
    os.environ.clear()
    os.environ.update(HOME=str(work), PATH=str(env_bin), LANG="C", TMPDIR="/tmp")
    cwd = work
    tic = time.monotonic()
    for block in blocks:
        for line in block.splitlines():
            command = shlex.split(line)
            if command == ["cd", "hello"]:
                cwd = work / "hello"
                continue
            if command[0] != "fastgentic":
                raise ValueError(line)
            if command[1] == "run":
                stack.enter_context(service(cli, cwd, *command[2:]))
                continue
            output = run(cli, *command[1:], cwd=cwd)
            if command[1] == "invoke":
                invocation = json.loads(output)
                assert invocation["status"] == "completed" and json.loads(
                    invocation["output_json"]
                ) == {"message": "hello"}
    exported = json.loads((cwd / "exported.json").read_text())
    run(cli, "validate", "exported.json", cwd=cwd)
    run(cli, "build", "exported.json", "-o", "revised.wasm", cwd=cwd)
    run(cli, "export", "revised.wasm", "-o", "revised.json", cwd=cwd)
    if exported != json.loads((cwd / "revised.json").read_text()):
        raise ValueError("The canonical JSON changed during the README round trip")
    print("README quickstart seconds", round(time.monotonic() - tic, 3), flush=True)
