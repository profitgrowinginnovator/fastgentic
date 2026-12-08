"""Compose the embedded observation profile from the qualified PR-12 adapter and data."""
import os
from pathlib import Path
import subprocess
import sys
from hashlib import sha256

root = Path(__file__).resolve().parents[2]
dev = Path(os.environ.get("P3_DEV_ROOT", "/private/tmp/fastgentic-p3-qualification"))
base = root / "target/pr-12"
output = root / "target/pr-14/embedded-infrastructure.wasm"
tool = dev / "wasm-tools-1.264.0-aarch64-macos/wasm-tools"
guest = base / "guests/wasm32-wasip3/debug"
subprocess.run(
    [
        sys.executable,
        root / "scripts/cargo-v4.py",
        "build",
        "--locked",
        "--offline",
        "--target",
        "wasm32-wasip3",
        "-p",
        "fastgentic-sqlite-provider",
        "--features",
        "audited-workforce,execution-history",
    ],
    cwd=root,
    env={**os.environ, "CARGO_TARGET_DIR": str(base / "guests")},
    check=True,
    timeout=600,
)
for output, definition, local in [
    (output, base / "definition.wasm", guest / "local-infrastructure.wasm"),
    (
        root / "target/pr-14/workforce-infrastructure.wasm",
        root / "target/pr-09/audited-profile/definition.wasm",
        root / "target/pr-09/audited-guests/local-infrastructure.wasm",
    ),
]:
    subprocess.run(
        [
            dev / "wac/bin/wac",
            "compose",
            root / "examples/infrastructure/local.wac",
            "-o",
            output,
            "--dep",
            f"fastgentic:data={definition}",
            "--dep",
            f"fastgentic:local={local}",
            "--dep",
            f"fastgentic:sqlite={guest/'sqlite-provider.wasm'}",
        ],
        check=True,
        timeout=180,
    )
    subprocess.run(
        [tool, "validate", "--features", "all", output], check=True, timeout=120
    )
    print("Composed embedded infrastructure", sha256(output.read_bytes()).hexdigest())

subprocess.run(
    [
        root / "target/pr-11/runtime/fastgentic-compiler",
        "build",
        root / "examples/onboarding/application.json",
        root / "target/pr-07/registry",
        root / "target/pr-14/onboarding",
    ],
    check=True,
    timeout=180,
)
