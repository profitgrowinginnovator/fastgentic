"""Offline regressions for baseline credential projection and exact API classification."""
from pathlib import Path
import runpy
import sys
import tempfile
import types
import unittest
from unittest.mock import patch
from inventory_urls import inventory_destination, asset_service

ROOT = Path(__file__).resolve().parents[2]
PG = runpy.run_path(str(ROOT / "scripts/pr10/postgres-profile.py"))
BASELINE = runpy.run_path(str(ROOT / "scripts/pr10/postgres-baseline.py"))
PREFLIGHT = runpy.run_path(str(ROOT / "scripts/pr13/api-preflight.py"))


class Boundaries(unittest.TestCase):
    def test_private_projection_requires_protected_storage(self):
        project = PG["write_binding_password"]
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            with patch.object(sys, "platform", "linux"), patch("subprocess.check_output", return_value="ext4\n"):
                with self.assertRaisesRegex(ValueError, "encrypted macOS volume or Linux tmpfs"):
                    project(folder, "synthetic-fixture-only")
            self.assertFalse((folder / "password").exists())
            with patch.object(sys, "platform", "linux"), patch("subprocess.check_output", return_value="tmpfs\n"):
                project(folder, "synthetic-fixture-only")
            self.assertEqual((folder / "password").stat().st_mode & 0o777, 0o600)
            self.assertEqual((folder / "password").read_text(), "synthetic-fixture-only")
            folder.chmod(0o755)
            with self.assertRaisesRegex(ValueError, "owner-only directory"):
                project(folder, "replacement")
            self.assertEqual((folder / "password").read_text(), "synthetic-fixture-only")

    def test_pool_file_requires_scram_verifier_and_exact_role(self):
        write = BASELINE["write_pool_users"]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "users"
            namespace = write.__globals__
            with patch.dict(namespace, sql=lambda *_: types.SimpleNamespace(stdout="raw-value")):
                with self.assertRaisesRegex(ValueError, "SCRAM verifier"):
                    write(path, ["fixture_role"])
                with self.assertRaisesRegex(ValueError, "invalid fixture role"):
                    write(path, ["fixture'; DROP ROLE owner"])
            self.assertFalse(path.exists())
            verifier = "SCRAM-SHA-256$4096:c3ludGhldGlj$not-a-live-key:not-a-live-key"
            with patch.dict(namespace, sql=lambda *_: types.SimpleNamespace(stdout=verifier)):
                write(path, ["fixture_role"])
            self.assertEqual(path.read_text(), '"fixture_role" "' + verifier + '"\n')

    def test_exact_inventory_hosts(self):
        for url in [
            "https://compute.googleapis.com.evil.test/x",
            "https://evil.test/compute.googleapis.com",
            "https://compute.googleapis.com@evil.test/x",
            "http://compute.googleapis.com/x",
            "https://user@compute.googleapis.com/x",
            "https://compute.googleapis.com:444/x",
        ]:
            with self.subTest(url=url), self.assertRaises(ValueError):
                inventory_destination(url)
        self.assertEqual(inventory_destination("https://compute.googleapis.com:443/x").hostname, "compute.googleapis.com")
        self.assertEqual(asset_service("run.googleapis.com/Service"), "run.googleapis.com")
        self.assertNotEqual(asset_service("evilrun.googleapis.com/Service"), "run.googleapis.com")
        self.assertIsNone(asset_service("run.googleapis.com"))

    def test_api_activation_requires_exact_service_id(self):
        risks = PREFLIGHT["risks"]
        self.assertEqual(risks({"evilcompute.googleapis.com"}, {}), [])
        self.assertEqual(len(risks({"compute.googleapis.com"}, {})), 2)


if __name__ == "__main__":
    unittest.main()
