# Private Cloud Run deployment

The public CLI can generate a Linux/amd64 runtime context and deployment plan offline. A live candidate requires an existing private Cloud Run service with a compatible baseline revision. The CLI stages a candidate at zero traffic. Traffic promotion is a separate operator action. [Qualification status](../evidence/PR-13.md)

## Configure the project

Place a `gcp` object in fastgentic.json. The executable configuration example is in the [isolated image test](../../scripts/pr13/image-test.py). Its localhost database and disposable signer apply only to the test environment.

| Fields | Operator input |
| --- | --- |
| project, region, service, repository, service_account | Cloud Run destination, existing regional Docker repository and dedicated runtime identity |
| deployment, trust, identity, public | Signed routes and manifests, trusted operations keys, fixed application principal, public capability-to-route map |
| runtime_base, linux_host, linux_host_sha256, linux_ingress, linux_ingress_sha256 | Pinned Python-free Linux base. The native release bundles the Linux host and ingress. An external override needs its SHA-256. |
| secrets | Guest binding source paths under /secrets mapped to numbered Secret Manager versions, including CA, connection configuration and password |
| network, subnet | Private route from the candidate to the external store |
| max_instances, vpc_egress | Required bounded service-wide maximum and optional VPC egress routing. The dedicated qualification sets max_instances to 1 and vpc_egress to all-traffic on its private subnet. The CLI includes the exact flags in its dry run. |
| scheduler_job, scheduler_target | Enabled regional OIDC job and expected HTTPS dispatcher URL. The existing job resumes executions owned by its configured application principal. Multi-principal scheduling is qualified under RD-15. |
| smoke_invoker, smoke | Internal caller with invoker access, capability, input and expected result |
| state_schema | Persistent execution-store schema version (currently 1) |

For offline packaging of a multi-application gateway, use a nonempty
`execution_stores` map keyed by tenant instead of `execution_store`. Give each
binding a tenant-matched service identity and a transport for the pinned
external PostgreSQL profile. List each public application route explicitly
in `gcp.public`. At least one route must point to the input artifact. The
packager verifies the signed routes and excludes infrastructure routes
from the public map. The legacy single-store image continues to take its
public routes from the input artifact alone. Both forms check readiness
through the execution host and its signed store bindings.

Provide execution limits and resource policy in the deployment. Give the store its own principal and TLS-enabled PostgreSQL binding. Restrict the smoke caller to the service. Restrict the runtime service account to the configured secret versions and network access. The build identity needs access to push to the selected repository and deploy as the runtime identity. The read-only inventory uses Cloud Run, Artifact Registry, IAM and Cloud Scheduler list access.

## Plan and operate

From the configured project, generate the context with `fastgentic package application.wasm --target cloud-run -o image`. Inspect the plan with `fastgentic deploy application.wasm --target gcp --dry-run`. Both commands verify signed components and run without cloud credentials.

For an approved live change, the same deploy command with `--yes` invokes Docker Buildx and calls Google APIs directly. Run inside the private ingress network, with Google Application Default Credentials, Docker buildx and permission to obtain an audience-bound ID token. The candidate returns its revision, tagged endpoint and immutable image digest after the smoke invocation. Cloud Run IAM admits callers to the transport. Gateway credentials select
independent application principals and tenant stores on the same service.
Configure `FASTGENTIC_GATEWAY_BEARER_FILE` for the direct smoke caller and in
the existing smoke job or execution dispatcher environment. The file contains
the current gateway bearer as bytes with no trailing newline. Give the
caller access only to its own secret and scopes. The job and direct smoke
send the Cloud Run ID token in `X-Serverless-Authorization` and the
application credential in `Authorization`. For a signed OIDC verifier,
set `FASTGENTIC_GATEWAY_IDENTITY` to its configured gateway identity name.
Refresh that assertion through its issuer and replace the mounted credential
through the existing secret-delivery mechanism.

Use `fastgentic status --target gcp` to read the latest ready revision, and `fastgentic logs --target gcp` for timestamp, severity, revision and HTTP status. Rollback takes an exact revision name. Inspect `fastgentic rollback --revision REVISION --dry-run` first. Executing with `--yes` requires ready revisions of the same service and compatible schema labels. Keep an earlier ready revision and its image digest for the rollback window.

## Cost and cleanup

Cloud Run requests, image storage, private networking, scheduler and database operation may incur charges. Scope qualification resources to a dedicated non-production target. After an approved test, restore traffic to the baseline before removing test revisions. An operator can delete a dedicated test revision with `gcloud run revisions delete REVISION --region REGION --project PROJECT`. Remove a dedicated image digest with `gcloud artifacts docker images delete IMAGE@DIGEST` once no retained revision uses it. Remove only fixture-owned jobs, bindings and data under their owner’s cleanup plan. [Cloud Run pricing](https://cloud.google.com/run/pricing)

In status output, `revision` identifies the latest ready revision. The `traffic` list gives the percentage routed to each serving revision. After rollback, the latest ready revision can receive zero traffic.
