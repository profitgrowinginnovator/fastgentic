"""Install the cloud and sovereign layouts into independent private TLS deployments."""
import os
import json
from pathlib import Path
import runpy
import subprocess
import tempfile

from qualify import build_layout, install_layout, public, root, stage, sha, pins, native

suite = runpy.run_path(str(root / "scripts/pr10/store-conformance.py"))


def main():
    os.umask(0o077)
    assert sha(native / "fastgentic-host") == pins["fastgentic-host"]
    app = root / "target/pr-10/retained-applications/invoice.wasm"
    assert (
        sha(app) == "32dd12f35af12ec3d73667d99fd95628722158ebbf16e8daea9f131134fc5860"
    )
    with tempfile.TemporaryDirectory(dir=root / "target/pr-11") as tmp:
        work = Path(tmp)
        key, pub = work / "key", work / "pub"
        subprocess.run(
            ["openssl", "genpkey", "-algorithm", "ED25519", "-out", key],
            check=True,
            timeout=10,
        )
        subprocess.run(
            ["openssl", "pkey", "-in", key, "-pubout", "-out", pub],
            check=True,
            timeout=10,
        )
        request = work / "input.json"
        request.write_text('{"approved":true}')
        for profile in ("cloud", "sovereign"):
            site = work / profile
            (site / "bindings").mkdir(parents=True)
            with suite["fixture"](site / "bindings/postgres") as db:
                payload = stage(
                    work,
                    app,
                    profile,
                    key,
                    profile + "-source",
                    suite["pg"]["endpoint"],
                    "validate",
                    "invoice.validate@1",
                    (),
                )
                layout = site / "oci"
                build_layout(payload, layout, key)
                release = install_layout(layout, site / "releases", pub)
                result = public(
                    "site", site, "run", release.name, "engine", "validate", "invoice.validate@1", request
                )
                assert result["status"] == "completed" and json.loads(
                    result["output_json"]
                ) == {"approved": True}, result
                rows = suite["admin"](
                    "SELECT status, record::jsonb->>'application_digest' FROM fastgentic_state.executions",
                    db,
                )
                assert rows.decode() == "Completed|" + sha(app), rows
                assert not (site / "state").exists()
                print(
                    profile,
                    release.name,
                    "private PostgreSQL",
                    rows.decode(),
                    flush=True,
                )


if __name__ == "__main__":
    main()
