"""Stage a minimal Linux runtime and use operator-configured Cloud Run infrastructure."""
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import time
import urllib.request


def image_context(app, g, dest, lib, public, run):
    dep = Path(g["deployment"]).resolve()
    cfg = json.loads(dep.read_bytes())
    trust = Path(g["trust"]).resolve()
    roots = json.loads(trust.read_bytes())
    if not roots or "development" in roots or cfg["trust_roots"] != roots:
        raise ValueError("production requires explicit non-development trust roots")
    dev = Path(".fastgentic/trust.json")
    if dev.exists():
        keys = {
            r["public_key"]
            for k, r in json.loads(dev.read_bytes()).items()
            if k == "development"
        }
        if any(r["public_key"] in keys for r in roots.values()):
            raise ValueError("development public key in production roots")
    if not cfg.get("resource_policy") or not cfg.get("execution_limits"):
        raise ValueError("production resource limits required")
    store = cfg["routes"][cfg["execution_store"]["route"]]
    cloud_digest = json.loads((lib / "profiles.json").read_bytes())["cloud"]["sha256"]
    if (
        not store.get("infrastructure")
        or not store.get("provider_transport")
        or hashlib.sha256((dep.parent / store["component"]).read_bytes()).hexdigest()
        != cloud_digest
    ):
        raise ValueError("production requires the qualified external durable store")
    if any(
        set(v) - {"tenant", "actor", "scopes", "authorization"}
        for v in cfg["identities"].values()
    ):
        raise ValueError("unsupported identity fields")
    if any(
        set(v)
        - {"component", "release", "infrastructure", "provider_transport", "files"}
        for v in cfg["routes"].values()
    ):
        raise ValueError("unsupported production route fields")
    if set(cfg) - {
        "identities",
        "routes",
        "resource_policy",
        "execution_limits",
        "execution_store",
        "trust_roots",
    }:
        raise ValueError("unexpected deployment keys")
    account = g["identity"]
    if (
        account not in cfg["identities"]
        or account == cfg["execution_store"]["identity"]
    ):
        raise ValueError("configure a separate application identity")
    routes = {}
    files = {}

    def copy(src, name):
        data = Path(src).read_bytes()
        (dest / name).write_bytes(data)
        files[name] = hashlib.sha256(data).hexdigest()

    included = False
    for name, route in cfg["routes"].items():
        if not re.fullmatch("[a-z][a-z0-9_-]{0,63}", name):
            raise ValueError("invalid route")
        component = (dep.parent / route["component"]).resolve()
        release = dep.parent / route["release"]
        info = json.loads(
            run(public, "inspect", component, "--trust", trust, "--release", release)
        )
        digest = info["manifest"]["sha256"]
        for mount in route.get("files", []):
            if not mount.get("read_only") or not re.fullmatch(
                r"/secrets/[a-z0-9_-]+", mount["path"]
            ):
                raise ValueError("only read-only Secret Manager mounts allowed")
        if component == app:
            included = True
            for alias, target in g["public"].items():
                if target == name:
                    routes[alias] = [name, info["manifest"]["contract"]]
        copy(component, digest + ".wasm")
        copy(release, name + ".release.json")
        route.update(component=digest + ".wasm", release=name + ".release.json")
    secret_paths = sorted(g["secrets"])
    for p in secret_paths:
        if not re.fullmatch(r"/secrets/[a-z0-9_-]+/[a-zA-Z0-9_-][a-zA-Z0-9_.-]*", p):
            raise ValueError("invalid projected secret file")
    if not included or set(routes) != set(g["public"]) or not routes:
        raise ValueError("application or public routes differ from deployment")
    host = Path(g.get("linux_host", lib / "fastgentic-host"))
    data = host.read_bytes()
    if (
        data[:6] != b"\x7fELF\x02\x01"
        or data[18:20] != b"\x3e\x00"
        or hashlib.sha256(data).hexdigest() != g["linux_host_sha256"]
    ):
        raise ValueError("expected a pinned Linux x86-64 host")
    copy(host, "fastgentic-host")
    (dest / "fastgentic-host").chmod(0o755)
    copy(lib / "ingress.py", "ingress.py")
    (dest / "deployment.json").write_text(json.dumps(cfg, sort_keys=True))
    health = {k: v for k, v in cfg.items() if k != "execution_store"}
    store = cfg["execution_store"]
    health["routes"] = {store["route"]: cfg["routes"][store["route"]]}
    (dest / "health-deployment.json").write_text(json.dumps(health, sort_keys=True))
    (dest / "health-request.json").write_text('{"op":"health"}')
    for n in ("health-deployment.json", "health-request.json"):
        files[n] = hashlib.sha256((dest / n).read_bytes()).hexdigest()
    files["deployment.json"] = hashlib.sha256(
        (dest / "deployment.json").read_bytes()
    ).hexdigest()
    (dest / "ingress.json").write_text(
        json.dumps(
            {
                "routes": routes,
                "files": files,
                "identity": account,
                "secret_paths": secret_paths,
            },
            sort_keys=True,
        )
    )
    base = g["python_base"]
    if not re.fullmatch(r"[a-z0-9.-]+/[a-z0-9_./-]+@sha256:[a-f0-9]{64}", base):
        raise ValueError("pin the Python base image by digest")
    (dest / "Dockerfile").write_text(
        f'FROM {base}\nWORKDIR /opt/fastgentic\nCOPY . ./\nUSER 65532:65532\nENV PYTHONDONTWRITEBYTECODE=1\nENTRYPOINT ["python3","-I","ingress.py"]\n'
    )
    # The image contains public manifests and configuration. Secret values stay in mounted files.
    for p in dest.iterdir():
        p.chmod(0o755 if p.name == "fastgentic-host" else 0o644)
    # These two files commit to the base image and all copied runtime payloads.
    metadata = {
        name: hashlib.sha256((dest / name).read_bytes()).hexdigest()
        for name in ("ingress.json", "Dockerfile")
    }
    return hashlib.sha256(json.dumps(metadata, sort_keys=True).encode()).hexdigest()


def read_cloud(cmd, timeout=120):
    return json.loads(subprocess.check_output([*cmd, "--format=json"], timeout=timeout))


def published_image(repository, metadata_file):
    digest = json.loads(metadata_file.read_bytes()).get("containerimage.digest")
    if not isinstance(digest, str) or not re.fullmatch(r"sha256:[a-f0-9]{64}", digest):
        raise ValueError("build did not report an immutable image digest")
    image = f"{repository}@{digest}"
    result = read_cloud(["gcloud", "artifacts", "docker", "images", "describe", image])
    if result["image_summary"]["fully_qualified_digest"] != image:
        raise ValueError("registry digest differs from the published build")
    return image


def placement(g):
    flags = []
    maximum = g.get("max_instances")
    if maximum is not None:
        if type(maximum) is not int or maximum < 1:
            raise ValueError("max_instances must be a positive integer")
        flags.extend(["--min", "0", "--max", str(maximum)])
    if bool(g.get("network")) != bool(g.get("subnet")):
        raise ValueError("configure both network and subnet")
    if g.get("network"):
        egress = g.get("vpc_egress", "private-ranges-only")
        if egress not in ("private-ranges-only", "all-traffic"):
            raise ValueError("vpc_egress must be private-ranges-only or all-traffic")
        flags.extend(["--network", g["network"], "--subnet", g["subnet"], "--vpc-egress", egress])
    elif "vpc_egress" in g:
        raise ValueError("vpc_egress requires a network and subnet")
    return flags


def create_first(g, values, image, run):
    """Create-only Cloud Run v2 call. A concurrent name collision cannot update a service."""
    parent = f"projects/{values['project']}/locations/{values['region']}"
    volumes, mounts = [], []
    for number, (path, versioned) in enumerate(sorted(g["secrets"].items())):
        secret, version = versioned.split(":")
        name = f"binding-{number}"
        volumes.append({"name": name, "secret": {"secret": secret, "items": [
            {"version": version, "path": "value"}]}})
        mounts.append({"name": name, "mountPath": "/run/fastgentic-volumes/" +
                       hashlib.sha256(path.encode()).hexdigest()})
    labels = {"fastgentic-schema": str(g["state_schema"])}
    template = {
        "labels": labels, "serviceAccount": g["service_account"], "maxInstanceRequestConcurrency": 1,
        "containers": [{"image": image, "volumeMounts": mounts,
                        "resources": {"limits": {"cpu": "1", "memory": "2Gi"}}}],
        "volumes": volumes,
    }
    if g.get("network"):
        template["vpcAccess"] = {
            "egress": {"private-ranges-only": "PRIVATE_RANGES_ONLY", "all-traffic": "ALL_TRAFFIC"}[
                g.get("vpc_egress", "private-ranges-only")],
            "networkInterfaces": [{"network": g["network"], "subnetwork": g["subnet"]}],
        }
    body = {"ingress": "INGRESS_TRAFFIC_INTERNAL_ONLY", "labels": labels, "template": template,
            "scaling": {"minInstanceCount": 0, "maxInstanceCount": g["max_instances"]}}
    token = run("gcloud", "auth", "print-access-token").decode().strip()
    def request(path, data=None):
        req = urllib.request.Request("https://run.googleapis.com/v2/" + path, data,
                                     {"Authorization": "Bearer " + token, "Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=45) as response:
            return json.load(response)
    op = request(parent + "/services?serviceId=" + values["service"], json.dumps(body).encode())
    deadline = time.monotonic() + 900
    while not op.get("done"):
        if time.monotonic() >= deadline:
            raise TimeoutError("initial service creation timed out; inspect its status before retrying")
        if not op["name"].startswith(parent + "/operations/"):
            raise ValueError("unexpected service operation")
        time.sleep(4)
        op = request(op["name"])
    if op.get("error"):
        raise ValueError("initial Cloud Run revision failed; inspect private service status and logs")


def deploy(c, g, values, app, lib, public, run):
    proj, region, svc = (values[k] for k in ("project", "region", "service"))
    repo = g["repository"]
    account = g["service_account"]
    if not re.fullmatch("[a-z][a-z0-9-]{0,60}", repo) or not re.fullmatch(
        r"[a-z][a-z0-9-]+@" + re.escape(proj) + r"\.iam\.gserviceaccount\.com", account
    ):
        raise ValueError("invalid repository or runtime service account")
    flags = ["--project", proj, "--region", region]
    base = ["gcloud", "run", "services"]
    urlsuffix = f"{region}-docker.pkg.dev/{proj}/{repo}/{svc}"
    with tempfile.TemporaryDirectory() as tmp:
        context = Path(tmp)
        stamp = image_context(app, g, context, lib, public, run)
        secret_args = []
        mounts = {
            m["path"]
            for r in json.loads((context / "deployment.json").read_bytes())[
                "routes"
            ].values()
            for m in r.get("files", [])
        }
        for path, reference in sorted(g["secrets"].items()):
            if not re.fullmatch(
                r"/secrets/[a-z0-9_-]+/[A-Za-z0-9_.-]+", path
            ) or not re.fullmatch(r"[a-zA-Z0-9_-]+:[1-9][0-9]*", reference):
                raise ValueError("expected versioned Secret Manager file reference")
            secret_args.append(
                "/run/fastgentic-volumes/"
                + hashlib.sha256(path.encode()).hexdigest()
                + "/value="
                + reference
            )
        if mounts != {str(Path(p).parent) for p in g["secrets"]}:
            raise ValueError("provider mounts and Secret Manager bindings differ")
        if not re.fullmatch("[a-zA-Z0-9_-]+", g["scheduler_job"]):
            raise ValueError("invalid external scheduler job")
        schema = g["state_schema"]
        if schema != 1:
            raise ValueError("unsupported persistent state schema")
        placement_flags = placement(g)
        tag = urlsuffix + ":" + stamp
        first = g.get("first_release", False)
        if type(first) is not bool or (first and not g.get("max_instances")):
            raise ValueError("first_release requires an explicit positive max_instances")
        plan = {
            **values,
            "application_sha256": hashlib.sha256(app.read_bytes()).hexdigest(),
            "release": stamp,
            "image": tag,
            "schema": schema,
            "scheduler_job": g["scheduler_job"],
            "ingress": "internal",
            "service_account": account,
            "secret_files": sorted(g["secrets"]),
            "secret_versions": dict(sorted(g["secrets"].items())),
            "scheduler_target": g["scheduler_target"],
            "network": g.get("network"),
            "subnet": g.get("subnet"),
            "initial_traffic": 100 if first else 0,
            "placement_flags": placement_flags,
        }
        if c["dry_run"]:
            return plan
        if not c["yes"]:
            raise ValueError("inspect --dry-run and pass --yes to deploy")
        if first:
            existing = read_cloud([*base, "list", *flags, "--filter", "metadata.name=" + svc])
            if existing:
                raise ValueError("initial release requires an unused service name")
            check_scheduler(g, values)
        else:
            check_existing(g, values)
        enabled = {
            r["config"]["name"]
            for r in read_cloud(
                ["gcloud", "services", "list", "--enabled", "--project", proj]
            )
        }
        if (
            not {
                "run.googleapis.com",
                "artifactregistry.googleapis.com",
                "cloudscheduler.googleapis.com",
                "secretmanager.googleapis.com",
            }
            <= enabled
        ):
            raise ValueError("required cloud services are unavailable")
        read_cloud(
            [
                "gcloud",
                "artifacts",
                "repositories",
                "describe",
                repo,
                "--location",
                region,
                "--project",
                proj,
            ]
        )
        read_cloud(
            [
                "gcloud",
                "iam",
                "service-accounts",
                "describe",
                account,
                "--project",
                proj,
            ]
        )
        policy = (read_cloud(["gcloud", "projects", "get-iam-policy", proj]) if first
                  else read_cloud([*base, "get-iam-policy", svc, *flags]))
        if any(
            m in ("allUsers", "allAuthenticatedUsers")
            for b in policy.get("bindings", [])
            for m in b["members"]
        ):
            raise ValueError("service grants public invocation")
        for ref in g["secrets"].values():
            secret, version = ref.split(":")
            status = read_cloud(
                [
                    "gcloud",
                    "secrets",
                    "versions",
                    "describe",
                    version,
                    "--secret",
                    secret,
                    "--project",
                    proj,
                ]
            )
            if status["state"] != "ENABLED":
                raise ValueError("disabled secret version")
        with tempfile.TemporaryDirectory() as metadata_dir:
            metadata_file = Path(metadata_dir) / "build.json"
            run(
                "docker",
                "buildx",
                "build",
                "--platform",
                "linux/amd64",
                "--push",
                "--tag",
                tag,
                "--metadata-file",
                metadata_file,
                context,
                seconds=1800,
            )
            image = published_image(urlsuffix, metadata_file)
        if first:
            create_first(g, values, image, run)
            rev = check_existing(g, values)
            status = rev["status"]
            ready = status["latestReadyRevisionName"]
            url = status["url"]
        else:
            rev = read_cloud(
                [
                    "gcloud",
                    "run",
                    "deploy",
                    svc,
                    *flags,
                    "--image",
                    image,
                    "--service-account",
                    account,
                    "--ingress",
                    "internal",
                    "--invoker-iam-check",
                    "--no-allow-unauthenticated",
                    "--no-traffic",
                    "--tag",
                    "candidate",
                    "--concurrency",
                    "1",
                    *placement_flags,
                    "--set-secrets",
                    ",".join(secret_args),
                    "--update-labels",
                    f"fastgentic-schema={schema}",
                    "--quiet",
                ],
                timeout=900,
            )
            status = rev["status"]
            ready = status["latestReadyRevisionName"]
            candidate = next(
                x
                for x in status["traffic"]
                if x.get("tag") == "candidate" and x.get("revisionName") == ready
            )
            url = candidate["url"]
        if g.get("smoke_job"):
            smoke = g["smoke"]
            if smoke["capability"] not in g["public"]:
                raise ValueError("unregistered smoke capability")
            job = read_cloud(["gcloud", "run", "jobs", "describe", g["smoke_job"], *flags])
            spec = job["spec"]["template"]["spec"]["template"]["spec"]
            if spec.get("serviceAccountName") != g["smoke_invoker"]:
                raise ValueError("private smoke job uses a different caller")
            command = base64.urlsafe_b64encode(json.dumps(
                {"url": url, "audience": status["url"], "smoke": smoke}).encode()).decode()
            result = read_cloud(["gcloud", "run", "jobs", "execute", g["smoke_job"], *flags,
                                 "--update-env-vars", "FASTGENTIC_SMOKE=" + command, "--wait",
                                 "--quiet"], timeout=420)
            if not any(c.get("type") == "Completed" and c.get("status") == "True"
                       for c in result.get("status", {}).get("conditions", [])):
                raise ValueError("private smoke execution did not confirm completion")
            return {"revision": ready, "candidate": url, "image": image, "promoted": first}
        # The operator runs inside the authorized ingress network using an ID token for the service.
        token = (
            run(
                "gcloud",
                "auth",
                "print-identity-token",
                "--audiences",
                status["url"],
                *(
                    ["--impersonate-service-account", g["smoke_invoker"]]
                    if g.get("smoke_invoker")
                    else []
                ),
            )
            .decode()
            .strip()
        )
        smoke = g["smoke"]
        if smoke["capability"] not in g["public"]:
            raise ValueError("unregistered smoke capability")
        req = urllib.request.Request(
            url + "/invoke/" + smoke["capability"],
            json.dumps(smoke["input"]).encode(),
            {"Authorization": "Bearer " + token, "Content-Type": "application/json"},
        )
        with urllib.request.urlopen(req, timeout=200) as res:
            out = json.load(res)
        if (
            out.get("status") != "completed"
            or json.loads(out["output_json"]) != smoke["expected"]
        ):
            raise ValueError("candidate smoke result differs")
        return {"revision": ready, "candidate": url, "image": image, "promoted": first}


def check_existing(g, values):
    flags = ["--project", values["project"], "--region", values["region"]]
    svc = read_cloud(
        ["gcloud", "run", "services", "describe", values["service"], *flags]
    )
    if (
        svc["metadata"]
        .get("annotations", {})
        .get("run.googleapis.com/invoker-iam-disabled")
        == "true"
    ):
        raise ValueError("invoker IAM check disabled")
    check_scheduler(g, values)
    return svc


def check_scheduler(g, values):
    job = read_cloud(
        [
            "gcloud",
            "scheduler",
            "jobs",
            "describe",
            g["scheduler_job"],
            "--location",
            values["region"],
            "--project",
            values["project"],
        ]
    )
    if (
        job["state"] != "ENABLED"
        or not job["httpTarget"].get("oidcToken")
        or not g["scheduler_target"].startswith("https://")
        or job["httpTarget"]["uri"] != g["scheduler_target"]
    ):
        raise ValueError("external authenticated scheduler unavailable")
