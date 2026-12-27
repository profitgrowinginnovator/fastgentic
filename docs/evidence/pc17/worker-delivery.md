# Separate worker identities for signed delivery

Run the existing timer test with the pinned PC-15 registry, the audited
SQLite test guest and the qualified compiler tools. The test checks
the registry against crates/events/tests/schedules/current.sha256 and
verifies the guest digest before dispatch. It uses fixture signing keys,
two synthetic warehouse requests and no model endpoint.

```sh
export FASTGENTIC_TEST_REGISTRY="$PWD/target/pc15/registry155"
cargo test --locked -p fastgentic-events --test schedules -- --ignored --exact current_signed_timer --nocapture
```

Set P3_DEV_ROOT to the directory containing wac/bin/wac (0.12.0) and
wasm-tools-1.264.0-aarch64-macos/wasm-tools. The SQLite guest is
target/pc155-guests/wasm32-wasip3/release/sqlite-provider.wasm with SHA-256
`a8e7f74d599377f00b7a69651d115b0572b0c77991bc18bda2b1fc7381c17189`.
The worker WASM digest was
`c8e87b50bbd752c82ff2752b3d7ada308e890d82e2738d7b5c0b2c86b6371064`.

The operator can schedule both subscriptions. Each consumer can consume
only its own subscription. The worker identities cannot issue a tick.
The test reopens the journal before delivery, rejects a duplicate tick
and reads the execution store to match each event ID to its consumer.
Both model requests must return an unavailable rejection. The separate
sale review remains pending with zero decisions.

This covers service identity separation in the existing scheduler.
The earlier SQLite fixture has no case activation. A production sale
still needs authenticated task delivery, original document verification,
a current generation check at reservation and submission, and successful
scoped inference. The scheduler test alone cannot establish those claims.

## Preparing an event for a worker

The workforce guest accepts `prepare_advice` on the internal service
channel. Supply the enrolled instruction, generation, task, revision and
request identifier. Bind the observing worker to the instruction pin.
Issue a separate `workforce:prepare:<digest>` grant over the SHA-256 of
the compact JSON array
`["prepare-v1",tenant,actor,pin,generation,task,revision,request]`.
Use the event's original revision and request identifier on redelivery.

The response contains a ticket with the current binding, original digest
and extraction digest. It carries no document text or authority to reserve.
The issuer must independently verify the executing release and authorized
source bytes before granting a reservation. Recheck authorization before
model dispatch. If a reservation already exists, reconcile the original
execution. Never change the request ID to retry an uncertain effect.

The signed test issuer uses synthetic evidence and grants for sale and
discount. This covers the handoff between preparation and reservation.
Live event issuance, file verification and inference remain separate gates.

## Signed structured requests on 26 December 2026

The workforce and policy tests use the source-built guest set below.
Use the qualified nightly compiler, SDK and WAC 0.12.0. Set WORK_BUILD to
a fresh absolute Cargo target directory, REGISTRY to the fixture registry
matching crates/events/tests/schedules/current.sha256 and P3_DEV_ROOT to
the qualified development tools. Build the local compiler first.

```sh
python3 scripts/cargo-v4.py build --locked --release --target wasm32-wasip3 --target-dir "$WORK_BUILD" -p fastgentic-sqlite-provider --features workforce --bin sqlite-provider -p fastgentic-records --bin flow-runtime --bin validate-records
cargo test --locked -p fastgentic --test signed_activation signed_ticket_projection -- --ignored --nocapture
cargo test --locked -p fastgentic-policy --test access evidence_on_signed_reservation -- --ignored --nocapture
```

The signed projection test uses the execution store pinned by
tests/signed/mod.rs. The initial direct invocation failed with Denied
because a nested provider with mounted storage requires journaling.
A missing WAC installation and a reference to the older portable registry
also failed before execution. With the current pinned registry and the
durable kernel path, the projection passed in 414.21 seconds. The
application SHA-256 was
`ddb3c57dc33a1ac914a8c1b33e883024f3e326d49ae806818cf569cf931a0b1f`.
The scoped analyst received the expected binding and both digests.
The signed reservation and revocation test passed in 527.69 seconds
with sale and discount test grants and fixture content.

The operator CLI also staged the repository's original DOCX, original
PMD and fare policy with independently supplied test extractions.
These runs verify signed pair integrity, tenant scope, replay and refusal
of stale selections. They do not generate authenticated extractions,
dispatch models or replace human signatories.

## Calculating the permissions for one assignment

Use the trusted operator's assignment file with tenant, actor,
instruction_pin, generation, task, revision and request. Keep this record
outside the model and browser. The pin is the enrolled instruction digest.
Use the ticket object inside the prepare response for the second command.

```sh
fastgentic-policy prepare-scopes assignment.json
fastgentic-policy reserve-scopes assignment.json < ticket.json
```

Each command produces a permissions array for just its own stage.
The reservation calculation rejects a different generation, task, revision
or request identifier. The guest independently checks the current instruction,
actor, task and evidence binding. A calculated digest does not authenticate
the caller or establish that a ticket is genuine. The issuer must verify
the assignment, ticket provenance and source evidence before signing.
The commands do not install grants or start workers.

## Verify a reservation against the selected policy

An operator can construct the exact invocation from the active profile,
the trusted assignment and the ticket supplied by the workforce guest.

```sh
fastgentic-policy plan-reservation PROFILE DIRECTORY < RESERVATION
```

DIRECTORY is the independently installed policy selection. RESERVATION is
a JSON object with assignment, instruction, ticket and execution. Use the
same enrolled instruction and execution ID as the signed permission. The
instruction pin hashes the compact JSON array containing the tenant and
instruction with recursively sorted object keys. The workforce component
digest must equal the release in that instruction. This command supports
the workforce route in profiles with per-request source evidence.

The tool locks selection during verification. It checks that the actor is
listed, the instruction has not expired, the task identifiers match, and
the signed permission names exactly the ticket's original and extraction.
It verifies the stored bytes before returning check, input_json and
permissions. Preserve the UTF-8 bytes of the decoded input_json string.
Reordering an object can change the input digest. Keep this output private.

The result is a plan for one invocation. It neither signs a grant nor
authorises a later invocation. The governed host must check current policy
again and the workforce guest must check activation, capacity and revision.
Never grant the worker a human signing identity.

```sh
cargo test --locked -p fastgentic-policy --test access reservation_requires_the_selected_ticket_evidence_even_when_cedar_permits
```

The test rotates from a general permission through a mismatched but valid
evidence pair to the exact pair. The CLI returns the approved bytes and
subsequently refuses the superseded profile with empty stdout.

The planner accepts the guest instruction schema only. The controller
and worker identities must be distinct, workers must be in strictly
ascending actor order, and there must be one to eight bindings. It rejects
an expired instruction and any serialized request larger than 16 KiB.
The original test request used insertion order and failed exact matching.
After canonical ordering the signed sale and discount run passed in
559.79 seconds. The test uses synthetic documents and grants.

## Synthetic passage consistency

The sale fixture now checks the document hash produced by the PMD compiler,
the review assignment, the analyst route and the passage in the review
overlay before emitting a package. This is fixture validation only.
The application still uses synthetic fixed prompts for manual requests.
This check neither extracts live client documents nor authorises inference.

Run `node --test scripts/orchestration/demo-inputs.test.mjs` for mismatched
text, role, revision, route, review eligibility and missing document tests.
All five tests passed. The assisted package built with the 0.5.4 tools
and root application SHA-256
`df6d16ded4664a7ab2a18ab6ea492ccf5d1dc58b0ea3ad9952a0b471a2566975`.

## Finding the next eligible request

Run `fastgentic-policy discover-scopes discovery.json` with exactly
`tenant`, `actor`, `instruction_pin` and a positive `generation`.
The operator signs the resulting observation and discovery permissions
only for the enrolled service identity. The discovery digest covers
`["discover-v1",tenant,actor,instruction_pin,generation]` as compact JSON.

Use the internal workforce command `next_advice` with the enrolled
`instruction`, current `generation` and matching `policy`. The guest
checks the active worker, firm, clearance and instruction. It selects
the earliest due eligible request, breaking ties by task ID. The reply
contains only `available`, `task` and `revision`. When unavailable the
task is empty and revision is zero. Ignore both in that case.

A candidate does not lock the task. Issue a separate preparation grant
for that revision. If a human intervenes, the preparation or reservation
may fail. Reconcile existing reservations before dispatching any model.
The shared browser cannot issue service commands.

## Planning preparation from discovery

Keep the trusted discovery configuration and enrolled instruction on the
service side. Combine them with the authenticated candidate response in
a JSON object with keys `discovery`, `instruction` and `candidate`.
Skip empty responses. Do not accept these values from a browser.

```sh
fastgentic-policy preview-preparation < pickup.json
fastgentic-policy plan-preparation profile.json floor < pickup.json
```

Preview computes the check for independent policy review. It grants
nothing. The selected signed profile must name a service actor and pin
the workforce release and exact input digest. The planner requires a
current instruction and matching enrollment pin. It returns the assignment,
check, permissions and canonical input JSON. Submit those exact bytes under
the indicated execution, with service authorization. The guest still checks
the live generation, clearance, document and human revision. A repeated
pickup produces the same request ID. Pass the returned assignment and a
verified preparation ticket to the reservation planner. Use a distinct
execution for reservation. Never retry an uncertain dispatch under a new ID.

The CLI computes plans offline. The caller remains responsible for signing,
authenticated dispatch and reconciliation.

## Replacing the evidence for an active subject

An authorized directory issuer may include `source` with `original`
and `extraction` SHA-256 values in the supersede change. The exact
change grant must include those fields. The issuer must verify and stage
the corresponding files independently. The provider stores references
only. A failed insert rolls back the entire replacement. Omitting source
preserves prior grants and keeps the replacement ineligible for AI pickup.

Create a new task against the replacement document. A prior decision or
ticket cannot authorize the replacement. Retain previous source files
for audit. Resolve uncertain reservations separately before reuse.

## Checking a queue read against installed policy

Supply a private JSON object containing the existing discovery object,
enrolled instruction, exact serialized work policy and an execution ID.
The four keys are `discovery`, `instruction`, `policy_json` and `execution`.
Supply the UTF-8 string hashed at enrollment. Reformatting the JSON
changes its digest. The workforce guest validates the typed policy.

```sh
fastgentic-policy preview-discovery < read.json
fastgentic-policy plan-discovery profile.json floor < read.json
```

The preview supplies the check for the issuer. Planning requires the
selected signed profile to allow that service identity, workforce release
and exact payload digest. The enrolled firm and policy digest must match.
The output includes the canonical input_json string and required scopes.
Preserve those bytes when dispatching through an authorized host. A
preview cannot authorize a call. The live guest must still confirm the
active generation, current assignment and capacity before returning a
candidate. Use a fresh execution ID for a new read.
