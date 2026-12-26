# Authorizing a resident deployment

Use the same signed envelope for the gateway and event operator. Keep the
policy signer outside the runtime. Provision a separate approval key for
each authorized human. Store the trusted public key and minimum revision in
the protected operator configuration. Never take these from request headers.

## Prepare a profile

Start with a minimal policy that permits one human to inspect metrics.
Replace the example expiry with a short deployment lifetime in Unix seconds.

```json
{
  "schema": 1,
  "revision": 1,
  "expires": 1893456000,
  "actors": [
    {"tenant":"north","id":"reader","kind":"human","roles":["operations"]}
  ],
  "resources": [
    {"tenant":"north","operation":"metrics","target":"platform",
     "owner":"reader","class":"operations"}
  ],
  "policies": [
    "permit(principal, action, resource) when { principal.roles.contains(resource.class) && principal.tenant == resource.tenant };"
  ]
}
```

This deliberately cannot deploy routes. Provision a service actor named
`@registry` and an explicit `deploy` resource per route before loading
components. Require the approved component SHA-256 in each resource's
`application` field. Deployment actors still need the underlying scopes.
An OIDC deployment also needs `authenticate` with target `human`, `service`
or `agent` matching the verified kind. A delegated agent names a human in
`delegator`. Each actor ID must be unique within a tenant.

1. Serialize the document once. Sign the bytes returned by
   `fastgentic_policy::signing_message` over that exact UTF-8 string with
   the policy key. The prefix is `fastgentic.policy.v1` followed by one zero byte.
   Construct an envelope with the unmodified string in `document` and the
   hex signature in `signature`. The envelope limit is 262144 bytes.
2. Set `gateway.authorization` in the image specification or `authorization`
   in the event operator profile to an object with `public_key` (hex),
   `minimum_revision` (positive integer) and `envelope` (object).
   The image builder inventories authorization.json and marks deployment.json
   with `authorization_required: true`. Set this flag manually in a standalone
   event deployment too. Use ResidentHost::load_governed for native embedding.
3. Use the [schema](../../crates/policy/src/v1.cedarschema) to check fields.
   Test a signed candidate in isolation with
   `cargo run --locked -p fastgentic-policy -- simulate profile.json < check.json`.
   Here profile.json is the authorization object and check.json matches
   [Check](../../crates/kernel/src/access.rs). Use empty strings for absent
   application and execution and the SHA-256 of empty bytes for empty inputs.
   The command reports a simulated decision and request digest. Simulation
   never invokes a capability or verifies a caller's deployment scopes.
4. Only activate after positive and negative tests. Engine::activate validates
   the entire replacement before swapping and rejects repeated or lower revisions.
   For a packaged deployment, replace the signed configuration and restart
   the replicas. Persist the new minimum revision independently before restart.
   Do not run replicas with different policy versions during emergency revocation.
   Roll back by signing the last known good rules at a higher revision after
   reconciling revocations. Obtain new approvals. Retain the execution database.

## Pin a policy across restarts

This candidate feature applies to native ingress, the trusted local event batch runner and governed SDK workspaces. The operator owns a durable directory outside the application image. Use a separate directory per deployment and grant replicas read-only access. The writer needs exclusive control and a filesystem supporting advisory locks and atomic rename. Treat the directory, the orchestrator settings and the startup environment as trusted operator inputs.

Verify the signing public key independently before selecting the first profile. From a trusted operator host with the matching policy tool, run the following commands using the real absolute directory.

```sh
install -d -m 0700 /var/lib/fastgentic/policy
fastgentic-policy install-floor authorization.json /var/lib/fastgentic/policy 0
```

Configure `FASTGENTIC_POLICY_FLOOR` on the ingress service and any governed event runner to point at that directory or its external read-only mount. Startup checks the exact signing key, signed document digest and revision against the stored selection. Missing, corrupted, older, changed and unapproved newer profiles prevent startup. Setting the variable also requires an inventoried authorization profile. Existing deployments without this variable retain package-only checking.

For `fastgentic-events`, include the signed profile under `authorization`
in the operator configuration. The selected directory must be absolute,
outside the directory containing the deployment file and separate from
writable application storage. A missing or invalid selection aborts before
the journal opens. Each new batch checks the floor once at startup.
Drain active batches before rotating policy. Removing the environment
setting restores legacy profile validation, so protect it independently
of the batch and set `authorization_required` in the deployment.
For the source-tree SDK server, use an existing `workspace_deployment`
whose deployment JSON declares `"authorization_required": true`. Put the
signed profile in `authorization.json` beside the operator-installed
`current.json`. Set `FASTGENTIC_POLICY_FLOOR` on this server to that
absolute directory. Keep it outside both the workspace and web root,
with neither tree inside the policy directory. Protect all ancestors
and keep the mount read-only. Use a regular file of at most 256 KiB.
The server checks the signed profile against the independent selection
before loading the resident workspace. Scheduled consumers and browser
operations on that host use the same policy. Do not put signing keys,
policy files or floor paths in an application descriptor or a request.

A workspace declaring authorization without the setting cannot start.
The inverse mismatch is also rejected. Seed-based streaming profiles
cannot use this opt-in. Legacy workspaces with neither setting keep their
existing route grants. The SDK server checks the selection at startup.
Drain and restart it when changing policy. This setting is unavailable
in the published 0.5.4 CLI.

For an upgrade from revision 1, first verify the replacement and drain the existing replicas. Run `fastgentic-policy install-floor next-authorization.json /var/lib/fastgentic/policy 1` and start the new image with its matching signed profile. The last argument is the expected current revision. Confirm the printed revision and check health before restoring traffic. A stale writer fails. If interrupted, inspect `current.json` before retrying. A leftover `install.partial` is ignored. Restore the last rules by signing them at a higher revision. Preserve the floor when restoring application backups. Never reset it to recover an old image. Changes take effect at startup and do not revoke already-running replicas.

## Choose resources

| Operation | Target and binding |
| --- | --- |
| gateway operations | `gateway:` plus the [operation name](../../crates/host/src/lib.rs), with the route for run, page and turn or `execution` otherwise. Input binds the serialized HostOperation. |
| catalogue, metrics | `platform` |
| deploy, discover, export | Route with component digest |
| create, turn, resume, read, cancel, deliver | Route with execution ID and signed application digest. Delivery includes revision, subscription, event ID and payload. |
| invoke | Top-level application or internal store route, component digest and actual input bytes |
| effect | Provider or tool route, target digest and actual input bytes |
| dispatch | Target route and calling component digest. Input binds effect name, contract, target digest and input digest. |
| delegate | Child route, parent digest, child execution ID, child component, granted scopes and input digest |
| event | Exact events scope including subscription. Emit includes due time and event digest. Replay binds the event ID. |
| consume | Subscription, pinned application, stable key and mapped input |

For private rows and knowledge, use `inputs` with allowed SHA-256 values
over the exact serialized operations. Default to no resource binding for
unqualified queries. Limit a store identity to its own execution-store route.
Grant explicit event scopes for install, webhook, transfer, step, publish
or receive when using the governed batch operator.

## Approve and audit

Set `approval: true` on the specific effect or dispatch resource that needs a
second person. Require `dispatch` for origin and effect-name binding.
Register an independent human with role `approver` and hex `approval_key`.
The reviewer must inspect the real proposed input, context and target through
a trusted channel and independently compute the request digest. Sign the
bytes from `approval_message(policy_sha256,tenant,approver,request_sha256,expires)`.
Add an object with tenant, approver, request, expires and hex signature to
the envelope's approvals array. Bind to the exact intended document before
activation. Expiry cannot exceed policy expiry. Identical retries retain the
same binding. The effect journal still owns deduplication.

Collect the native adapter's JSON stderr records in a protected audit sink.
Each contains the revision, policy and request digests, outcome and reason.
A write failure denies the operation. For durable acknowledgement supply an
Engine audit callback that returns true only after successful persistence.
Retain signed profiles for incident review. Never log raw tokens or inputs.

## Require evidence for an exact request

This source-tree option requires the policy engine described in
[ADR 0077](../adr/0077-exact-request-evidence.md). It is not in CLI 0.5.4.
Use it only with a governed host and a protected policy profile. Set
`evidence_root` beside `public_key` in that profile. Mount an absolute,
immutable local directory read-only to the host and outside all guest
mounts. The directory and its ancestors must be controlled by the operator.

For each trusted original and extraction, place the bytes at
`<root>/<sha256(tenant UTF-8)>/<sha256(bytes)>`. Use regular files between
1 byte and 8 MiB each. Do not use links. Authenticate which extraction
belongs to the original before signing. Remove read access or revoke
the policy if that relationship changes.

In the signed resource, pin `application`, allowlist `inputs` and add
`evidence`, a nonempty array of objects with three lowercase SHA-256 strings.
Each `request` is the result of `fastgentic_policy::request_digest` on the
exact kernel Check. The other two fields are `original` and `extraction`.
For an agent, sign its request and the request with its human delegator's
actor ID separately. Both must bind the same two digests.

The event consumer checks the raw event key. Invocation uses the execution
ID with its `evt-` prefix for event deliveries. Dispatch binds the calling
application to the effect, contract, target digest and input digest. Pin
each operation separately. A direct invoke proves the target release only.
A permitted check does not issue a service credential, reserve work or
deliver any evidence to a model. Keep the signed policy floor and the
provider's own grants in force. Use simulation to check denial after
removing an object in an isolated test deployment.

Use the independently installed policy floor to bind the exact evidence
root path on restart. Changing it requires a newer revision and operator
selection. The operator must protect the mount behind that path from
replacement. Unix checks the hard-link count at runtime. On other systems
exclude hard links when provisioning the immutable tree.

### Bind an outbound JSON field

For a dispatch resource, set the same optional `dispatch` object on both
the human and agent evidence entries. Supply `effect`, `contract`,
`target_sha256`, `constants_json`, `field`, `prefix` and `suffix`.
Use the actual effect ID and target component digest. Encode the constant
object as compact JSON **inside a string**, with recursively sorted keys,
integer numbers only, at most 12 nesting levels below the root and a
32 KiB limit. Omit the variable field entirely. The two literal strings
together may occupy up to 8 KiB. Keep secrets and case data out of them.

The policy inserts the complete verified UTF-8 extraction (nonblank,
at most 32 KiB) between those literals, preserving whitespace. The worker
must serialize that object with the same sorted keys and compact encoding.
Even an otherwise allowed request fails if its bytes differ. Deny direct
model invocation independently. Omitting the constraint checks only the
file digests. An explicit null is invalid.

### Separate reservation from advice submission

On a governed host, constrain the workforce resource to the exact
reservation request first. A ticket grant permits the provider to check
the reservation. By itself it does not distinguish candidate digests.
Keep direct and alternative routes closed unless they enforce the same
constraints. The provider cannot attest the caller's release on direct
invocation.

After the issuer verifies the candidate, add the exact proposal input
digest and its own evidence binding in a higher signed policy revision.
Keep the worker identity, original execution, ticket, task revision and
source pair fixed. Use the same protected publication and revision floor
as for the initial policy. For a delegated agent include the matching
human binding. The model and browser must have no policy signing key.

On revocation remove the submission input and its binding together.
A subsequent denied request cannot determine whether an earlier attempt
committed. After a confirmed reservation, use only the exact original reserve
request and execution to recover status under their own authority.
Reserve can create a new slot. Treat an unexpected `reserved` response
during recovery as a reconciliation case and never dispatch automatically.
A closed slot says nothing about human approval. Reconcile uncertain
effects before taking further action. The source-tree test exercises
policy changes in memory and does not provision an issuer or automate
policy distribution.

### Stage a verified source and extraction

Use a trusted publisher account on a private local filesystem. Prepare
the tenant directory described above, install the approved floor and
keep consumers stopped during provisioning. Give the publisher exclusive
write access to both directories. The host needs read-only access.
Workspace and batch startup reject evidence trees overlapping deployment
assets. Workspace startup also rejects overlap with the web root.

```sh
fastgentic-policy stage-evidence "$PROFILE" "$FLOOR" "$ORIGINAL" "$EXTRACTION" < "$CHECK"
```

Supply the exact kernel Check used to approve the request. The command
locks policy rotation and requires the selected profile, a current Cedar
permit and signed evidence for this request. It checks the source and
extraction against their signed digests before writing. A dispatch binding
also requires an exact match to the reconstructed model input. A successful
response contains only the request digest and staged flag.

Existing identical objects can be reused. Each new object is created
exclusively. An interruption between objects can be recovered by running
the same command again. If interrupted during a file write, keep consumers
stopped, verify the affected digest and quarantine the partial object
before retrying. The publisher will never replace a mismatched object.
Do not restore deliberately withdrawn evidence. Rotate the signed policy
to revoke the request before removing its files. Restart consumers with
the selected profile after verification.

The command checks bytes against a trusted pairing. The operator must
authenticate the source, verify how the extraction was produced and approve
the pairing independently. Staging issues no worker grant or signature.

### Forward committed events in the resident runner

The trusted SDK profile can add a `forward_from` object to `schedules`.
Each key is a destination subscription and its value is the originating
subscription. For example, `{"checks":"intake","notice":"checks"}`
routes an intake emission through checks and then to notice. Keep
`intake` in `labels`, and keep the other two outside it. Only scheduled
roots appear in the browser control list. At most 32 additional links
are allowed. Every chain must lead to a labelled root. Cycles are refused.

Install the destination as a signed nonscheduled subscription with
source `urn:fastgentic:ORIGIN`. The configured runner must be the
destination's emitter and hold `events:inspect:ROOT` for the signed schedule,
`events:inspect:ORIGIN`,
`events:forward:DESTINATION`, `events:transfer:DESTINATION` and
`events:step:DESTINATION`. Policy checks cover both polling and the
specific emission. Execution uses the destination's signed consumer
identity. Never give the runner the consumer's credentials.

Use a fresh journal if prior results must stay out of scope. The first
cycle starts at the earliest committed emission for that pair. Each
cycle advances at most one emission per link. A signed filter mismatch
advances with an audited disposition. Invalid input, lost authority
and capacity errors leave the offset in place. Repair the underlying
condition before restarting. An interruption after enqueue can repeat
admission of the same event ID. The journal deduplicates it. Removing a
link stops automatic processing and retains its offset and pending work.
Pausing the source does not revoke previously queued work. Revoke worker
authority separately and keep per-task generation checks in force.
