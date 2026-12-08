"""Sign validation against one composed invoice application and run the frozen host."""
import hashlib
import json
from pathlib import Path
from qualification_binaries import binary
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
base = root / "target/pr-06"


def digest(file):
    return hashlib.sha256(file.read_bytes()).hexdigest()


with tempfile.TemporaryDirectory(dir=base) as work:
    directory = Path(work)
    host = Path(shutil.copy2(binary(root, "fastgentic-host"), directory))
    compiler = Path(shutil.copy2(binary(root, "fastgentic-compiler"), directory))
    frozen = {file: digest(file) for file in (host, compiler)}
    key = directory / "test.der"
    subprocess.run(["openssl", "genpkey", "-algorithm", "ED25519", "-outform", "DER",
                    "-out", key], check=True)
    public = subprocess.check_output(["openssl", "pkey", "-inform", "DER", "-in", key,
                                      "-pubout", "-outform", "DER"])
    der = key.read_bytes()
    assert len(der) == 48 and der[:-32].hex() == "302e020100300506032b657004220420"
    seed = directory / "seed"
    seed.write_bytes(der[-32:])
    expiry = 4102444800000
    package = directory / "package"
    subprocess.run([compiler, "build", root / "examples/invoice/application.json",
                    base / "registry", package, "test", seed, "synthetic",
                    "invoice.validate@1", str(expiry), "validate"], check=True, timeout=600)
    component = package / "application.wasm"
    assert digest(component) == digest(base / "application/application.wasm")
    deployment = package / "deployment.json"
    deployment.write_text(json.dumps(dict(
        routes={"validate": dict(component=component.name, release="application.release.json")},
        identities={"tester": dict(actor="tester", tenant="synthetic", scopes=["invoke:validate"])},
        trust_roots={"test": dict(public_key=public[-32:].hex(), valid_until_unix_ms=expiry,
                                  revoked=False)})))
    request = package / "request.json"
    request.write_text('{"approved":true}')
    result = subprocess.check_output([host, "run", deployment, "tester", "validate",
                                      "invoice.validate@1", request], timeout=180)
    assert json.loads(result) == {"approved": True}
    assert all(digest(file) == before for file, before in frozen.items())
    print(json.dumps(dict(host=digest(host), compiler=digest(compiler),
                          application=digest(component), result=json.loads(result))))
