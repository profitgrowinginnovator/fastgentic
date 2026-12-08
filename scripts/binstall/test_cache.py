"""Verify the extraction boundary without downloading release assets."""
import hashlib
import io
from pathlib import Path
import tarfile
import tempfile
import unittest
import zipfile

from launcher import unpack


class CacheTests(unittest.TestCase):
    def extract(self, folder, name, kind=tarfile.REGTYPE, corrupt=False):
        payload = io.BytesIO()
        with tarfile.open(fileobj=payload, mode="w:gz") as tar:
            entry = tarfile.TarInfo(name)
            entry.mode = 0o755
            entry.type = kind
            tar.addfile(entry)
        data = payload.getvalue()
        spec = {"root": "release", "size": len(data),
                "sha256": hashlib.sha256(data if not corrupt else b"").hexdigest()}
        with zipfile.ZipFile(io.BytesIO(), "w") as bundle:
            bundle.writestr("payload.tgz", data)
            return unpack(bundle, Path(folder), spec)

    def test_executable_in_private_cache(self):
        with tempfile.TemporaryDirectory() as folder:
            release = self.extract(folder, "release/bin/fastgentic")
            self.assertEqual((release / "bin/fastgentic").stat().st_mode & 0o777, 0o700)

    def test_invalid_archives(self):
        for name, kind, corrupt in [
            ("release/../../outside", tarfile.REGTYPE, False),
            ("release/bin/fastgentic", tarfile.SYMTYPE, False),
            ("release/bin/fastgentic", tarfile.REGTYPE, True),
        ]:
            with self.subTest(name=name, kind=kind, corrupt=corrupt), tempfile.TemporaryDirectory() as folder:
                with self.assertRaises(ValueError):
                    self.extract(folder, name, kind, corrupt)


if __name__ == "__main__":
    unittest.main()
