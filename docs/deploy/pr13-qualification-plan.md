# Private Cloud Run qualification

Destination: greentic-demos, europe-west2. The last approved inventory found zero regional services and repositories, no dedicated Fastgentic runtime identity and a disabled Scheduler API. The owner approved the dedicated four-hour qualification and £20 estimated incremental expenditure threshold on 2026-12-08. The candidate deployment command requires an existing private baseline.

| Resource | Proposed scope |
| --- | --- |
| Cloud Run | Dedicated service fastgentic-pr13; internal ingress, invoker IAM enabled, concurrency 1. Use a private baseline and one zero-traffic tagged candidate. |
| Registry | Regional Docker repository fastgentic-pr13. Push only the two test builds. Record and deploy their immutable digests. |
| Runtime identity | fastgentic-pr13-runtime. Grant access only to the specific fixture secret resources. Keep deployer, invoker and scheduler authority separate. |
| External state | Isolated non-production PostgreSQL database and restricted role, reachable over the supplied private network and subnet. Apply the retained schema-v1 migration to the fresh database. Use versioned Secret Manager references for binding, CA and password. |
| Scheduling | Regional OIDC job fastgentic-pr13-tick targeting the authorised HTTPS dispatcher. The dispatcher must select due work, deliver its execution ID and tolerate duplicate delivery. |
| Smoke invocation | A named invoker inside the internal ingress boundary. Use a service-audience ID token, synthetic inputs and the unchanged signed application. |

## Dedicated bootstrap requested by the owner

Use only greentic-demos in europe-west2, with global resources limited to the dedicated VPC, IAM accounts and associated service enablement. Proposed lifetime is four hours from the first creation. Proposed spend threshold is £20, subject to a regional estimate before the first write. Assign teardown to the provisioning operator. Abort if the estimate exceeds the threshold or teardown cannot finish inside the window. Billing notifications can lag and do not enforce a hard cap. [Cloud Billing budgets](https://cloud.google.com/billing/docs/how-to/budgets)

| Fixture | Proposed provisioning |
| --- | --- |
| Network | Custom-mode VPC fg13-net, subnet fg13-run (10.93.0.0/24) with Private Google Access. Check range availability first. Assign Cloud Run direct VPC egress, route all traffic through this subnet, and configure private Google access to the run.app endpoint. [Direct VPC egress](https://cloud.google.com/run/docs/configuring/vpc-direct-vpc) · [Internal ingress](https://cloud.google.com/run/docs/securing/ingress) |
| Database | Private-only, single-zone Cloud SQL PostgreSQL 16 instance fg13-pg, Enterprise edition, 1 vCPU, 3.75 GiB memory and 10 GiB storage. Reserve fg13-psa (10.94.0.0/24) and create the private services connection on fg13-net. Create database fg13. Separate migration, application and read-only inspection roles. Verify the database hostname and chain against the signed provider's TLS requirements before deploying a revision. [Private services access](https://cloud.google.com/sql/docs/postgres/configure-private-services-access) |
| Credentials | Fixture-only secrets fg13-pg-binding, fg13-pg-ca and fg13-pg-password with numeric versions. Grant access per secret to fastgentic-pr13-runtime, with separate role-specific bindings for migration, inspection and dispatcher. Generate credentials at execution time. |
| Caller and scheduler | Dedicated identities fg13-tick, fg13-dispatch and fg13-smoke. OIDC job fastgentic-pr13-tick targets the internal service fg13-dispatch, with service URL as audience. It may invoke only that dispatcher. Dispatcher receives a read-only view of due fixture IDs, filters to one tenant and makes bounded authenticated calls to the application /resume endpoint. A one-shot job fg13-smoke uses the same VPC path for the authenticated canary smoke and independent record inspection. Qualify the dispatcher locally against PostgreSQL, including duplicate delivery, before creating billable resources. |
| Rollout | Regional repository and private service fastgentic-pr13. Cap each Cloud Run service at one instance, minimum zero. Use two immutable image digests on the application service. Record the resulting tagged revision URLs before testing rollback. |
| Teardown | Pause the scheduler, collect redacted evidence, then remove the fixture job, services, test identities and grants, secrets, images, database, private services connection, reserved range, subnet and VPC in dependency order. Record remaining resources and deferred charges. Leave shared project APIs enabled. |

The proposed project-level API changes cover Cloud Run, Scheduler, Artifact Registry, SQL Admin, Compute, Service Networking, Secret Manager and IAM only as needed. Stop on any naming conflict, unsupported TLS configuration, missing permission, range overlap or an unexpected shared dependency. No public ingress or production data are part of this plan.

## Live acceptance sequence

1. Capture existing IAM, routing, scheduler and traffic configuration. Bootstrap only the named test resources in the approved scope. Keep owner-provided shared infrastructure under its existing lifecycle.
2. Install the baseline privately. Invoke a signed capability, retain its execution ID and query PostgreSQL independently for its checkpoint and effect receipt.
3. Inspect the CLI dry-run. Confirm the destination, network/subnet, secret versions, scheduler target and zero initial traffic. Publish the candidate, verify the digest from the local build receipt against the registry, and invoke the tagged revision with authentication.
4. Read live status and redacted logs. Replace the revision, use the same external store and verify recovery of the original execution. Observe a due execution being delivered by the external scheduler and verify its receipt count after redelivery.
5. Restore the compatible baseline revision. Read back traffic, invoke the baseline and confirm state continuity. Record revision names, image digests, timestamps and query results with secrets excluded.
6. Stop the fixture job and remove only approved test resources. Record costs and teardown. Keep PR-13 open if any live assertion is unverified.

### Dispatcher binding

The dispatcher source is in deployment/dispatcher. Apply ready.sql as the migration owner using psql variables tenant, actor and reader. For the hello qualification those first two values are acme and caller. Grant the reader login access to this view alone. Configure PGHOST with the TLS-verified database hostname, PGDATABASE, PGUSER, PGSSLROOTCERT and the reader password through a versioned secret. FASTGENTIC_SERVICE_URL is the private application's canonical service URL and token audience. The dispatcher obtains its own short-lived ID token from Cloud Run metadata. The IAM-authenticated scheduler sends an empty POST to /tick.

Each tick selects at most four runnable or lease-expired IDs and sends one bounded resume per ID. A failed tick returns HTTP 503. Subsequent ticks rediscover eligible work from PostgreSQL. Allow at least 800 seconds for the sequential worst case in both Cloud Run and the scheduler attempt deadline. The view covers runnable checkpoint delivery and expired claims. A timer that still requires the store's WakeTimers transition needs a separate provider-mediated wakeup before it becomes eligible.

Build the dispatcher image with an explicitly reviewed Debian-based Python base digest, verify and deploy its immutable output digest, and configure internal ingress with invoker IAM. Local qualification tests the dispatcher algorithm, signed resume endpoint and the actual database. The metadata identity exchange, private networking and live scheduling require the GCP rollout.

## Preflight on 2026-12-08

The refreshed login accessed the active project with billing enabled. All 26 queried project permissions for provisioning and teardown were granted. The released public CLI queried the unused service name fg13-preflight-20261208. Status returned service absent and logs returned an empty list. No cloud resources were created or modified during these checks. [Status](../evidence/pr-13/preflight-cli-status.log) · [Logs](../evidence/pr-13/preflight-cli-logs.log)

The documented dedicated private services access topology cannot meet the four-hour deadline for verified teardown. After Cloud SQL deletion, Google retains producer resources for four days and rejects private connection deletion in that interval. The plan's stop condition therefore applies before the first write. Options are dedicated private self-managed PostgreSQL within the four-hour window, or separate approval for delayed network cleanup with Cloud SQL. The regional price estimate and autonomous expiry mechanism must be established for the selected topology before provisioning. [Google VPC private connection deletion](https://docs.cloud.google.com/vpc/docs/configure-private-services-access#delete_a_private_connection)

The owner subsequently retained Cloud SQL and approved delayed cleanup and verification of the network. The four-hour limit for active workloads and the £20 estimated incremental spend threshold still apply. Start database deletion before the deadline. Remove the remaining private connection, range and VPC after Google releases the producer resources.

### December 8 pre-provisioning estimate

For London the Cloud SQL Enterprise table lists USD 0.0496 per vCPU-hour and 0.0084 per GiB-hour. Four hours at 1 vCPU and 3.75 GiB is USD 0.325 before storage. The estimate reserves USD 1 for database compute, 10 GiB of SSD and retained backup storage. Two 1-vCPU services and one single-task 1-vCPU job at a conservative USD 0.00004/vCPU-second plus USD 0.000005/GiB-second for 2 GiB each over the entire four hours sum to USD 2.16. Reserve USD 5 more for images, limited same-region traffic, secret versions, short scheduler and cleanup requests, and redacted logs. Planning total USD 8.16. At a conservative budgeting allowance of £1.25 per USD, estimated incremental expenditure is £10.20. This is a forecast, not a billing limit. Recalculate for additional workload, instance counts, retained billable resources or longer active execution. Cloud SQL deletion and scale caps must be enforceable before starting. [Cloud SQL regional pricing](https://cloud.google.com/sql/pricing) · [Cloud Run London pricing tier](https://cloud.google.com/run/pricing) · [Scheduler pricing](https://cloud.google.com/scheduler/pricing)

Activating the four missing project APIs created an auto-mode default VPC and four default firewall rules at 09:10 UTC. The dedicated qualification requires neither the default VPC nor these rules. No application or database was deployed. The unexpected-resource stop condition applies pending the owner's disposition. [Activation inventory](../evidence/pr-13/compute-activation.log)

### API activation preflight

Run `python3 scripts/pr13/api-preflight.py --project greentic-demos` before enabling project services. The command reads the enabled APIs. If Compute is missing, it checks the effective default-network and automatic Editor-grant policies. It exits with an error if either side effect is possible or the policy cannot be read. Inspect the projected changes before enabling dependencies. Inventory the resulting networks, subnets, firewall rules and IAM bindings after activation. An existing default network never serves as the qualification network.

This Cloud SQL design requires Compute networking for its dedicated private VPC, subnet, private services connection and Cloud Run direct VPC attachment. The local Fastgentic runtime and examples require no GCP networking. [Live guard output](../evidence/pr-13/api-preflight.log)

The owner authorized removal after dependency and provenance verification. The default network and its generated resources were removed. The original four-hour window still ends at 13:10:55 UTC on December 8, measured from the first resource creation at 09:10:55 UTC. Only the dedicated Cloud SQL network cleanup may extend beyond that deadline. [Verified removal](../evidence/pr-13/default-removal.log)

### Extended qualification window and database identity

The owner extended the December 8 workload deadline by one hour to 14:10:55 UTC. The total incremental expenditure threshold is still £20. The SQL expiry backstop must fire at 13:45 UTC or earlier to leave time for deletion. Delayed cleanup applies to the dedicated private services connection and its dependent network resources.

For PostgreSQL over private services access, select the Google-managed shared CA mode and require encrypted connections. The signed provider connects to the private IP and uses the instance DNS name for TLS server-name verification. Configure the DNS name returned for this instance and its matching trust anchor. The default per-instance CA supplies a DNS subject alternative name only with Private Service Connect. Verify the peer certificate before admitting a revision. [Cloud SQL server identity verification](https://docs.cloud.google.com/sql/docs/postgres/configure-ssl-instance)

### Customer-managed CA retry budget, December 8

The cumulative limit remains £20. Cloud Audit Logs put the first database's create and final delete operations at 13:04:34 and 13:24:29 UTC. The first dispatcher, application and migration jobs existed for less than an hour. The Linux image builder ran locally. For the first run, allow $0.25 for SQL, $0.54 for an hour of Cloud Run and the full original $5 allowance for ancillary services. For the retry, retain the original $8.16 four-hour allowance and add $0.67 for one active DevOps CA day and $0.90 for three issuances. At the existing £1.25 per dollar planning allowance this totals £19.40. These estimates exclude free-tier credits and do not establish actual billed charges. Reforecast before provisioning additional capacity, crossing a CA billing day, or issuing more certificates. The original dedicated network's retention is still under independent cleanup.

Cloud Billing's catalog endpoint rejected the account-specific SKU query because the Cloud Billing API is disabled. The published daily SKU and Google CA Service price table supply the estimate. Configure a single regional DevOps pool, one managed-key CA, no CRL or CA object publication, a pool-scoped SQL service identity grant, one undotted synthetic SAN, and certificate validation against the chosen root. [CA pricing](https://cloud.google.com/certificate-authority-service/pricing) · [Daily SKU 5692-A193-FD0C](https://assets.applytosupply.digitalmarketplace.service.gov.uk/g-cloud-14/documents/92315/494305572460402-pricing-document-2024-05-07-1339.pdf#page=472)
