"""Audit the proposed Git contents without passing ignored developer state to the scanner."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
listed = subprocess.check_output(
    ["git", "ls-files", "-coz", "--exclude-standard"], cwd=root
)
paths = sorted({Path(os.fsdecode(p)) for p in listed.split(b"\0") if p})
with tempfile.TemporaryDirectory(prefix="fg-git-audit-") as temporary:
    scratch = Path(temporary)
    tree = scratch / "source"
    for rel in paths:
        source = root / rel
        if source.is_symlink():
            raise SystemExit(f"Review symlink before including it: {rel}")
        target = tree / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
    report = scratch / "findings.json"
    scan = subprocess.run(
        ["gitleaks", "dir", str(tree), "--no-banner", "--redact=100",
         "--max-archive-depth=2", "--report-format=json", "--report-path", str(report)],
        capture_output=True, timeout=300, cwd=scratch
    )
    if scan.returncode not in (0, 1) or not report.is_file():
        raise SystemExit(f"Gitleaks failed with exit {scan.returncode}")
    hits = json.loads(report.read_text())
    print("Gitleaks",subprocess.check_output(["gitleaks","version"],text=True).strip(),
          "files",len(paths),"findings",len(hits))
    for hit in hits:
        print(hit["RuleID"], hit["File"], hit["StartLine"])
    if hits or scan.returncode:
        raise SystemExit(1)
