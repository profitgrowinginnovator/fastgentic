"""A signed future identity provider requires no network, filesystem or vendor decoder."""
from pathlib import Path
import json
import runpy
import subprocess
import tempfile

test = runpy.run_path(str(Path(__file__).with_name("broker-profile.py")))
out, pg, sign = test["out"], test["pg"], test["sign"]


def check():
    host = pg["candidate_host"]()
    wasm = out / "fixtures/kernel-fixture.wasm"
    pins = dict(composed=pg["sha"](wasm))
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        work = Path(tmp)
        key = work / "key"
        subprocess.run(
            ["openssl", "genpkey", "-algorithm", "ED25519", "-out", key],
            check=True,
            timeout=5,
        )
        identities = {
            actor: dict(
                tenant="acme",
                actor=actor,
                scopes=["invoke:app"],
                authorization=dict(route="policy", contract="future.policy@1"),
            )
            for actor in ["reviewer", "widen", "cross", "expired"]
        }
        release = sign(
            work,
            key,
            identities,
            "profile",
            wasm,
            dict(
                policy=dict(
                    capability="policy-fixture",
                    contract="future.policy@1",
                    max_grants=["identity:validate"],
                )
            ),
            pins,
        )
        apps = sign(
            work,
            key,
            identities,
            "app",
            wasm,
            dict(app=dict(capability="echo", contract="test.app@1", max_grants=[])),
            pins,
        )
        apps["routes"]["app"]["infrastructure"] = False
        release["routes"].update(apps["routes"])
        pg["write"](work / "deploy", release)
        pg["write"](work / "request", dict(case="synthetic"))
        for actor, error in [
            ("reviewer", None),
            ("widen", "invalid identity grant"),
            ("cross", "invalid identity grant"),
            ("expired", "identity grant expired"),
        ]:
            r = subprocess.run(
                [
                    host,
                    "run",
                    work / "deploy",
                    actor,
                    "app",
                    "test.app@1",
                    work / "request",
                ],
                capture_output=True,
                text=True,
                timeout=60,
            )
            if error:
                assert r.returncode == 1 and error in r.stderr, r.stderr
            else:
                assert r.returncode == 0 and json.loads(r.stdout) == {
                    "case": "synthetic"
                }, r.stderr
            print(actor, r.returncode, error or "accepted", flush=True)


if __name__ == "__main__":
    check()
