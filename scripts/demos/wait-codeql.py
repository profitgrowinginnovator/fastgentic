"""Require successful Rust analysis for this exact snapshot, not just faster languages."""
import json
import os
import subprocess
import time

repository = os.environ["GITHUB_REPOSITORY"]
commit = os.environ["GITHUB_SHA"]
deadline = time.monotonic() + 1200
while time.monotonic() < deadline:
    analyses = json.loads(subprocess.check_output([
        "gh", "api", f"repos/{repository}/code-scanning/analyses?ref=refs/heads/main&per_page=100"
    ], text=True, timeout=60))
    rust = [a for a in analyses if a.get("commit_sha") == commit
            and a.get("category") == "/language:rust"]
    if rust:
        if rust[0].get("error"):
            raise SystemExit("Rust CodeQL analysis reported an error; publication blocked")
        print(json.dumps({"commit": commit, "rust_codeql": "success", "analysis": rust[0]["id"]}))
        break
    print("Waiting for this commit's /language:rust CodeQL upload", flush=True)
    time.sleep(30)
else:
    raise SystemExit("Rust CodeQL configuration unavailable after 20 minutes; publication blocked")
