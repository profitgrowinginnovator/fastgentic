"""Read-only preflight for enabling the APIs used by the private Cloud Run profile."""
import argparse
import json
import subprocess

REQUIRED = {
    "compute.googleapis.com", "servicenetworking.googleapis.com", "sqladmin.googleapis.com",
    "cloudscheduler.googleapis.com", "artifactregistry.googleapis.com", "run.googleapis.com",
    "iam.googleapis.com", "secretmanager.googleapis.com",
}


def risks(missing, policies):
    missing = set(missing)
    if not missing.intersection({"compute.googleapis.com"}):
        return []
    checks = {
        "compute.skipDefaultNetworkCreation": "Compute activation can create a project-wide default VPC, regional subnets and inbound firewall rules",
        "iam.automaticIamGrantsForDefaultServiceAccounts": "Compute activation can grant a default service account a project-wide Editor role",
    }
    return [message for key, message in checks.items() if policies.get(key) is not True]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--project", required=True)
    args = parser.parse_args()
    enabled = subprocess.check_output(["gcloud", "services", "list", "--enabled", "--project",
                                      args.project, "--format=value(config.name)", "--quiet"],
                                     timeout=90, text=True).split()
    missing = REQUIRED.difference(enabled)
    policies = {}
    if missing.intersection({"compute.googleapis.com"}):
        for name in ("compute.skipDefaultNetworkCreation", "iam.automaticIamGrantsForDefaultServiceAccounts"):
            policy = subprocess.check_output([
                "gcloud", "resource-manager", "org-policies", "describe", "constraints/" + name,
                "--effective", "--project=" + args.project, "--format=json", "--quiet",
            ], timeout=60, text=True)
            policies[name] = json.loads(policy).get("booleanPolicy", {}).get("enforced", False)
    alerts = risks(missing, policies)
    print(json.dumps({"project":args.project, "missing":sorted(missing), "activation_risks":alerts}, indent=2))
    if alerts:
        raise SystemExit("Stop before API activation. Have the project owner resolve the project-wide side effects.")
