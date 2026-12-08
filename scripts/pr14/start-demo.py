"""Start the installed loopback demo with its bundled signed-profile resources."""
from pathlib import Path
import runpy

entry = Path(__file__).resolve().parent / "runtime/scripts/pr14/demo.py"
runpy.run_path(str(entry), run_name="__main__")
