"""Export the signed travel component through the public CLI and rebuild its canonical definition."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "scripts/pr12"))
from fixture import binding
from travel_site import TravelSite


def run(*args, cwd):
    subprocess.run(args, cwd=cwd, check=True, timeout=300)


with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    showcase = sys.argv[1:] == ["--showcase"]
    site = TravelSite(work, 49171, showcase=showcase)
    build = root / ("target/pr-16" if showcase else "target/pr-15")
    canonical = (build / "travel/definition.json").read_bytes()
    route = site.deploy["routes"]["itinerary"]
    (work / ".fastgentic").mkdir()
    (work / ".fastgentic/trust.json").write_text(json.dumps(site.deploy["trust_roots"]))

    def export(component, signature, filename):
        alias = work / "application.wasm"
        shutil.copyfile(component, alias)
        shutil.copyfile(signature, alias.with_suffix(".release.json"))
        run("fastgentic", "export", alias, "-o", work / filename, cwd=work)
        assert (work / filename).read_bytes() == canonical

    export(route["component"], route["release"], "first.json")
    compiler = Path(os.environ["FASTGENTIC_RELEASE_LIB"]) / "fastgentic-compiler"
    run(
        compiler,
        "build",
        work / "first.json",
        build / "registry",
        work / "recompiled",
        cwd=root,
    )
    caps = json.loads(canonical)["capabilities"]
    second = site.sign(
        "second",
        work / "recompiled/application.wasm",
        {
            "itinerary": binding(
                "itinerary", "travel.itinerary@1", caps["itinerary"]["permissions"]
            )
        },
        False,
    )["routes"]["itinerary"]
    export(second["component"], second["release"], "second.json")
    print(
        "Verified both signed exports match the compiler canonical definition byte for byte"
    )
