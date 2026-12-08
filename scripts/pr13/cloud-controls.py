"""Exercise Cloud Run preflight and rollback guards without contacting Google."""
import importlib.util
from pathlib import Path
import json
import tempfile
import unittest
from unittest.mock import patch

root = Path(__file__).resolve().parents[2]


def load(name):
    spec = importlib.util.spec_from_file_location(name, root / "cli" / (name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


cloud = load("cloud")
driver = load("driver")


class Controls(unittest.TestCase):
    destination = {
        "project": "sample-project",
        "region": "europe-west2",
        "service": "example",
    }
    cfg = {
        "scheduler_job": "tick",
        "scheduler_target": "https://dispatcher.example/tick",
        "state_schema": 1,
    }

    def test_status_after_rollback(self):
        status = {"latestReadyRevisionName": "candidate", "traffic": [
            {"revisionName": "baseline", "percent": 100},
            {"revisionName": "candidate", "tag": "candidate"},
        ]}
        with patch.object(driver, "command", return_value=json.dumps({"status": status})):
            result = driver.cloud({"target": "gcp", "op": "status"}, {"gcp": self.destination})
        self.assertEqual(result["revision"], "candidate")
        self.assertEqual(result["traffic"], [{"revision": "baseline", "percent": 100}])

    def test_qualification_placement(self):
        config = dict(network="fixture", subnet="run", vpc_egress="all-traffic", max_instances=1)
        self.assertEqual(cloud.placement(config),
                         ["--min", "0", "--max", "1", "--network", "fixture",
                          "--subnet", "run", "--vpc-egress", "all-traffic"])
        self.assertEqual(cloud.placement({}), [])
        self.assertEqual(cloud.placement(dict(network="n", subnet="s"))[-1], "private-ranges-only")
        for invalid in (dict(max_instances=0), dict(max_instances=True), dict(vpc_egress="all-traffic"),
                        dict(network="n"), dict(config, vpc_egress="public")):
            with self.assertRaises(ValueError):
                cloud.placement(invalid)

    def test_job_must_target_configured_dispatcher(self):
        job = {
            "state": "ENABLED",
            "httpTarget": {
                "oidcToken": {"audience": "dispatcher"},
                "uri": "https://unrelated.example/tick",
            },
        }
        with patch.object(cloud, "read_cloud", side_effect=[{"metadata": {}}, job]):
            with self.assertRaisesRegex(ValueError, "scheduler"):
                cloud.check_existing(self.cfg, self.destination)

    def test_registry_must_confirm_the_digest_from_this_build(self):
        repository = "example.invalid/project/repo/service"
        digest = "sha256:" + "a" * 64
        image = repository + "@" + digest
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "build.json"
            path.write_text(json.dumps({"containerimage.digest": digest}))
            for observed in (image, repository + "@sha256:" + "b" * 64):
                with patch.object(
                    cloud,
                    "read_cloud",
                    return_value={
                        "image_summary": {"fully_qualified_digest": observed}
                    },
                ) as read:
                    if observed == image:
                        self.assertEqual(cloud.published_image(repository, path), image)
                    else:
                        with self.assertRaisesRegex(
                            ValueError, "registry digest differs"
                        ):
                            cloud.published_image(repository, path)
                    self.assertEqual(read.call_args.args[0][-1], image)
            path.write_text("{}")
            with self.assertRaisesRegex(ValueError, "immutable image digest"):
                cloud.published_image(repository, path)

    def test_disabled_invoker_iam(self):
        existing = {
            "metadata": {
                "annotations": {"run.googleapis.com/invoker-iam-disabled": "true"}
            }
        }
        with patch.object(cloud, "read_cloud", return_value=existing):
            with self.assertRaisesRegex(ValueError, "invoker IAM"):
                cloud.check_existing(self.cfg, self.destination)

    def rollback(self, schema, observed=100):
        calls = []

        def read(cmd):
            calls.append(cmd)
            if "revisions" in cmd:
                return {
                    "status": {"conditions": [{"type": "Ready", "status": "True"}]},
                    "metadata": {
                        "labels": {
                            "serving.knative.dev/service": "example",
                            "fastgentic-schema": schema
                            if "example-old" in cmd
                            else "1",
                        }
                    },
                }
            if "update-traffic" in cmd:
                return {}
            return {
                "status": {
                    "traffic": [{"revisionName": "example-old", "percent": observed}]
                }
            }

        api = {
            "read_cloud": read,
            "check_existing": lambda *_: {
                "status": {
                    "traffic": [{"revisionName": "example-current", "percent": 100}]
                }
            },
        }
        c = {
            **self.destination,
            "target": "gcp",
            "op": "rollback",
            "yes": True,
            "dry_run": False,
            "revision": "example-old",
        }
        with patch.object(driver.runpy, "run_path", return_value=api):
            try:
                return driver.cloud(c, {"gcp": self.cfg})
            finally:
                self.assertEqual(
                    any("update-traffic" in cmd for cmd in calls), schema == "1"
                )

    def test_mixed_schema_rejected_before_traffic_update(self):
        with self.assertRaisesRegex(ValueError, "incompatible revision schemas"):
            self.rollback("2")

    def test_readback_required(self):
        with self.assertRaisesRegex(ValueError, "traffic not confirmed"):
            self.rollback("1", 0)
        self.assertEqual(
            self.rollback("1"), {"revision": "example-old", "traffic": 100}
        )


if __name__ == "__main__":
    unittest.main()
