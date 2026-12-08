"""Generate the release starter from packed SDKs in a source-tree CI run."""
import argparse
from pathlib import Path
import runpy
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[3]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("destination", type=Path)
dest = parser.parse_args().destination.resolve()
dest.parent.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    stage = Path(tmp)
    assets = stage / "sdk"
    assets.mkdir()
    shutil.copyfile(root / "examples/embedded-react-native/NativeApp.jsx", assets / "NativeApp.jsx")
    shutil.copyfile(root / "examples/embedded-react-native/StarterApp.jsx", assets / "StarterApp.jsx")
    shutil.copyfile(root / "sdk/babel.config.js", assets / "babel.config.js")
    for part in ("client", "react", "react-native"):
        subprocess.run(["npm", "pack", "--ignore-scripts", "--pack-destination", stage],
                       cwd=root / "sdk/packages" / part, check=True, timeout=60)
    subprocess.run(["npm", "pack", "@react-native-community/template@0.88.2",
                    "--ignore-scripts", "--pack-destination", stage], cwd=stage, check=True, timeout=90)
    runpy.run_path(str(root / "cli/sdk_init.py"))["generate"](
        stage, dict(target="react-native", directory=dest, packages=stage))
