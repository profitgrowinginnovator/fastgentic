# PC-17 · Human and digital conveyancing review

The approved one-click design runs in the signed shared webchat. The
[installed sale rehearsal](#installed-sale-rehearsal) follows the five
participants through document review, consent, signing and simulated
registration. The [design guide](../prototypes/pc17/README.md) preserves
the original prototype. The sale is synthetic. Signatures and financial
decisions remain with separately authenticated participants.

## Closeout assessment of the preceding work

| Work | Verified scope | Why formal acceptance remains open |
| --- | --- | --- |
| PC-13 · `b83f070` | Local checks, independent review and [six platform installer jobs](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51021574723) for 0.5.1 qualification | Owner kept live qualification blocked. An authorised operator must still install, roll out policy, exercise revocation and roll back with a real external store and workload identity. |
| PC-14 · `84831f9` | Reviewed local sample across five projects. Warm CLI p95 86.28 ms passed. Cached edit p95 5.342 s exceeded 5 s. | Meet the edit goal, compare equivalent browser and container workloads, verify longer retention and rerun against accepted PC-13. |
| PC-15 · `85d560e` | Reviewed shared webchat, local invitation and signed invoice and onboarding transitions. | Verify server-backed queues and paging, durable handoffs, application and embedded-client migration, recovery, rollback and final review against accepted dependencies. |

This closes the review of the available evidence. It leaves each active
brief in place. There is no PC-16 dependency. The new preview does not
change acceptance of any predecessor.

## What ran

Two isolated SDK profiles served exactly the same JavaScript and CSS.
The only application inputs are the seven JSON files in the two prototype
directories. Both use the same generic records flow, execution store,
presentation catalogue and SDK gateway. Digital cases also call the signed
`fastgentic.worker@1` capability through a WASI P3 model adapter and the
local Rig process. A successful worker turn has a 12-token output ceiling,
no tools and no permission to sign, transfer or change a record. Each
question is fixed in the synthetic flow. The text is compared internally
and never bound to the display. No inference was claimed for human cases.

See the [reproduction instructions](../prototypes/pc17/qualification.md)
for commands, isolated development grants, manual walkthroughs and checks.
Local tooling used Fastgentic 0.5.1, Node 24.18.0, Playwright 1.61.0,
Chromium 159.0.8154.6, axe-core 4.11.0 and Ollama with Gemma 3.
The profile uses the locally installed model tag. Pin the model digest,
provider and inference settings before relying on reproducible evaluations.

| Artifact | SHA-256 |
| --- | --- |
| Shared app.js | `d5481363a6ba1fbee86ad5b538f3a5b46035a5d015972b4c2c5779dc77609356` |
| Shared app.css | `6f6c0d031822c105b6c3740527f480831184122cabcb25846af442f09feee377` |
| Human review | `426aa4a308f936857e06db5d469992109377bd65329543520126636eec49f1a2` |
| Human sale | `735fe59dc2da77c77cd74a266dbc28a8dfe2d5fedaa28b18d54b371d6e5085b6` |
| Digital review | `25dba09a4f40fa509252c820b01710e77c45c5eddf46e2ebe9e7cdf375a027f1` |
| Digital sale | `7aa0d03a77b247e21d979b796eef6eb7a136881f89cbd579b02c6973e4c9f24c` |
| Worker | `9a4c32b67d6c0c24a20910ef911f6d2fae51611a01b3e6788ac227f64cf0149f` |
| Model adapter | `99ebf7e04b56666195a3f36e746ec55d629a2c7c1f40750f6d059b31701fe336` |
| History store | `82137d6e97e774198fc1b61eed883cb38bbe0513a7ee7a794c95178847bfa314` |

## Rebuild and checks

Rebuilding with fresh development keys and profiles reproduced all seven
WASM binaries and both sets of index.html, app.js and app.css byte for byte.
The signed release envelopes and local credentials are per installation.
The [browser evidence](../prototypes/pc17/browser.json) and
[visual evidence](../prototypes/pc17/visual.json) contain no invitations.

- `cargo fmt --all --check` passed.
- `cargo clippy --locked --offline -p fastgentic -p fastgentic-contracts -p fastgentic-distribution -p fastgentic-release-installer -p fastgentic-ingress --features fastgentic-ingress/cloud-jobs --all-targets -- -D warnings` passed in 6m 06s.
- `cd sdk && npm ci --offline --no-audit --no-fund && npm test` passed
  all 77 tests.
- `CARGO_NET_OFFLINE=true python3 scripts/check-native-boundary.py`
  passed the native allowlists and WIT checks.
- `python3 scripts/audit-source.py` found no secrets with Gitleaks 8.30.1
  on the initial source set. The final review files are checked separately.

## Browser findings and corrections

- All 16 browser paths passed. Each file exercised the first secondary
  action and the full primary sequence in both modes. Each test reopened
  the record, checked the outcome, checked that the first action was gone
  and returned to the list. The action and navigation portion took 1.301
  to 5.646 seconds per path. These are functional checks, not benchmarks.
- 56 same-state screenshot pairs matched at 1440, 390 and 320 pixels
  in light and dark. No horizontal overflow or automated WCAG 2.0/2.1
  A/AA violations were detected in those states. The bundle also contains
  eight outcome views. Pixel stability is not a historical baseline.
- Early flow definitions failed sandbox lowering. Initialising both sides
  and reducing the decision tree let the signed definitions compile.
  The first model generated an invented financial claim during a private
  test. That version was stopped. A bounded check then caught unexpected
  text and returned a manual review outcome. The smaller model was
  inconsistent. The final Gemma questions returned the expected labels
  in twelve direct checks and the signed browser flows. Exact text matching
  is intentionally conservative. A changed line ending can cause a referral.
- The first consent test expected a disabled button. The shared webchat
  uses required HTML validation. The corrected test submitted the unchecked
  form, verified the missing value and then exercised the checked action.

## Remaining work and rollback

The two designs change by JSON alone and reuse PC-15 components. The
gateway discovers the signed exports. A private development registry and
explicit model grants are still needed. The mode is selected by profile.
This is a single-actor rehearsal from offer acceptance, with signed facts
and simulated receipts. It lacks the five-role purchase, independent
firm workers, cited DOCX and PMD review, exchange authority, registration,
durable queues, revocation, replay, failure recovery, performance and
migration proof. A referral ends the exercise. There is no staffed queue.
The global completion label describes the request, which can be confusing
on a held file. Verify a clearer distinction in shared webchat with PC-15.

Add typed worker outcomes, grounding, timeout handling and a durable manual
review continuation before production use. Prove them on another app.
No old code or data was removed. Stop the local listeners and adapter to
withdraw the previews. The previous profiles and signed releases remain
independent. No dependency gate is unlocked. Human design review,
independent exact-revision review and full qualification remain open.

## Shared actions and five-role rehearsal, 22 December 2026

The [walkthrough](../demos/webchat.md) uses the shared JSON-render webchat. The role-specific controls are built from the authenticated detail read, document grants and task offers. The workspace configuration supplies labels. File selection, task opening and confirmation remain separate. No application-specific renderer, service or CSS was added.

The combined branch was based on a374ab7 plus the PC-17 design material and three CI drafts. The Fastgentic CLI and signed synthetic WASI P3 applications came from the existing local rehearsal. The new SDK was built with Node 24.18.0 and TypeScript 5.9.3. Both the portfolio and test workspace produced JavaScript SHA-256 237da9810dcf90d927f294614c88f2b68d9e38f8996f4f207de2f42c80dd5338 and CSS SHA-256 d6a0146170edd577498a89c56bb8e5169aa4c304ff8874175b9308201f1af617. A separate invoice binding exercised the same bundle in the SDK tests.

The local Chromium run used 13 synthetic sales, nine assigned to each professional, with the complete signing path on CASE-01. Five authenticated pages shared a browser context. The test checked invalid file rejection, removal and tab return, two submissions, both price decisions, DOCX comparison and signatures, the estate agent's review, then the PMD signatures using house-signing.mjs in resume mode. The house-clearance.mjs test exercised all nine subsequent decisions. [Browser scans](pc17/accessibility.json) and [clearance scans](pc17/clearance-a11y.json) reported zero violations for the selected WCAG A and AA rules in 26 states. The first run left a separate review waiting. It was completed through the SDK. The fresh run explicitly recorded that review through webchat.

The [audit](pc17/portfolio-audit.log) verified both deliveries and the journal. The test adjusted the fixture row count to 13 and scoped completion and registration counts to CASE-01 because other sales already had completion history. The total depends on reads, inspections and refreshes. It is not a performance benchmark. The rehearsal used a locally built PMD validator from the pinned source, synthetic assignments and a separately provisioned receiver. It does not qualify the published installer, the digital worker journey, migration or integrated benchmarks.

### Review corrections

After review of 2b30e25, the webchat preserves the visible name of a selected file and blocks resubmission after an uncertain response. A fresh authorised read decides whether to show the request again. The details pane includes the current task offers and pending upload. The optional [portfolio fixture](../../examples/house-buying/signing/delivery/README.md#reproduce-the-webchat-portfolio) now provides the illustrated assignments, documents and upload requests. The original 30-sale seed remains the default.

The updated SDK built with JavaScript SHA-256 a361a2ae33e1bd3d0526a2e1ac3a416b70000d5e354a5f6726ffd1b30c8f846b for the digital, human portfolio and browser test configurations. The CSS digest was unchanged. All 80 SDK tests and the strict workspace type check passed. On a fresh extended seed the assignment check passed. The disposable browser test house-upload-recovery.mjs lost one accepted response and verified that the next read removed the request without replay. The local fixture copy explicitly pinned the locally built PMD validator. The repository retains the distribution pin. The final sale audit with --portfolio passed on the previous completed store. The entire sale has not been replayed after these review changes.

A separate signed digital exercise used the local Rig adapter with Gemma 3 and reached the Willow Avenue exchange consent step in 10.54 seconds after selecting Run checks. The first launch found an existing owner of the model binding. A fresh isolated profile with its own binding directory and store resolved that conflict. This is a single observation of a four-file exercise, outside the integrated benchmark. See the [result](../demos/screens/digital-after.png).

On return from a document or selection in the queue, workspaces with the
new action section now read the selected matter again. A fresh local
Chromium run of `sdk/tests/house-upload-recovery.mjs` confirmed one buyer
submission despite a dropped response and a fresh seller read after
**Back to case** without a duplicate upload prompt. The two builds
produced the same JS digest
`93fc96d88dfb4136af967cac71e6886d4304b029b1995f6a1f0bc067a13e961f`.
All 80 SDK tests and the workspace TypeScript check passed. The broader
sale rehearsal above used the earlier build.

### Five-role assisted document review

[Local reproduction and limits](../prototypes/pc17/firm-review/README.md).
The optimised 0.5.1 qualification host built from the kernel at 9e6e73d
with Rust 1.97.0. The signed-runtime suite passed nine tests, including
identity and guest limits. Kernel Clippy, formatting and native and WIT
boundaries passed. The permission change and ADR received independent
local review. The wider identity limit changes admission, as described in
[ADR 0065](../adr/0065-principal-scope-projection.md).

In a fresh local factory, the first entry took 10,394 ms. The Chromium run of
`sdk/tests/house-firm-review.mjs` opened five roles in one profile. The three
work lists each had nine matters. The buyer's mortgage review reached the
fee finding in 939 ms and the seller's fixture review reached the exclusion
finding in 924 ms. These are individual observations with local Gemma,
including UI time, outside performance qualification. The execution store
showed one model receipt and one analyst receipt per firm. Both decisions
stayed open until the browser test clicked the human action. Both records
then showed reviewed and the webchat showed Complete. The rehearsal used
the separately built local PMD test validator noted above.

Earlier attempts failed on identity capacity, missing plan grants, too many
steps before the decision, missing action bindings and stale receipt text.
The shared review spans two private grant sets. The runtime correctly
redacts its output. The card uses authorised status and the test checks the
underlying record separately. The debug host timed out during startup.
No failed model invocation was retried in place.

| Local artifact | SHA-256 |
| --- | --- |
| Optimised CLI | `f591156003c94dfeb83c0bc05cdb05ea4db69e0a716baeadd3fb40dafb38561a` |
| Portfolio | `7a44f1c3a4eda2e41859fa470f0cdcd602124e398459b44f36b3f1fc615e6711` |
| Analyst application | `1439e5f706175a5e934e63e3427fef050b93b0c45f9629bdff9f0cd84f4423ec` |

This uses the same webchat digest as the navigation correction. No frontend
or gateway fork, new production launcher or SQL was introduced. No legacy
path was retired. Real delegated queue work, new evidence retrieval,
exception routing, full digital settlement parity, accessibility and
regression gates, integrated performance and owner acceptance remain open.

### Reviews on the case, 22 December 2026

The owner confirmed that document actions belong below the case summary.
The existing approved action section now accepts offers for the listed
revisions. Both home-sale configurations opt in. Opening a file only
displays the evidence. The signed review flow still checks the actor,
assignment and revision. No runtime, SQL or application-specific frontend
was added. Other workspaces keep the earlier placement by default.
The current list requires one metadata call per revision, up to eight on
a page. A future bulk availability read could reduce that cost.

The signed human and assisted fixtures passed the five-role Chromium
exercise in `sdk/tests/house-firm-review.mjs`, with `--manual` on the human
run. Both private reviews disappeared on return only after confirmation.
The final assisted build reached the fee and fixtures findings in 912
and 954 ms on this machine. These observations include local inference
and are outside performance qualification. Isolated test adapters used
ports 49621 and 49622 with corresponding local signed grants. The local
PMD validator exception above still applies. Earlier test runs used a
preliminary build before the accessible task labels were refined.

The final browser JS SHA-256 was
`4fb47cde3da3f51e91caecb6429205a4a0bbcd16e034fe18a1204a67b2b05406`.
All 84 SDK tests, strict workspace type checking and the existing upload
recovery test passed. A synthetic invoice test exercised the same discovery
code with different route names, revision inputs and permission flags.
Axe reported zero violations across both firm case lists at 320, 390 and
1440 pixels in both themes. These checks do not qualify autonomous queue
pickup, visual regression or the outstanding release gates.

## One-click conveyancing design decision · 25 December 2026

The owner approved the interactive Home moves preview for implementation.
One property gets five participant sessions. One start activates the two
separately authorised firms' agents for present and future work. The
preview showed pause, resume and escalation to clients. Each firm retains
control of its delegation. Private evidence stays inside its firm. Offers,
exchange consent, signatures, independent attestations and payment authority
remain with the assigned humans. The preview used simulated transitions
and the shared presentation renderer at 1440, 390 and 320 pixels.
This decision covers design only. Product acceptance is outstanding.

At 6fc6b16e the assisted walkthrough still requires both reviewers to
request and confirm findings. The child execution in ADR 0012 inherits
the parent actor. A child alone cannot represent a separately authenticated
firm. The existing workforce provider checks membership and qualification,
but its claim and decision operations grant powers that an advisory worker
does not need.

### Admission control qualification

The optional directory instruction exposes start, pause and resume through
the existing workforce screen. No house profile enables it yet. An active
generation records permission only. ADR 0076 lists the dispatch and
evidence requirements still outstanding.

On macOS the workforce provider suite passed 25 tests. The ignored
browser_activation test exercised a disconnected session, reload and three
states with Chromium 1255, axe and the native provider. At widths 320,
390, 1024 and 1440 in both themes, all 24 captures passed a second run
using WORK_ACTIVATION_BASELINE set to the first WORK_SHOTS directory.
These are repeatability checks pending human review. The separate
browser_work test stopped at discount-390-light.png with 42 changed
pixels against a limit of 40, also with the original 6fc6b16e browser
script and the same provider. The threshold and references are unchanged.

With WORK_BUILD set to the P3 build directory, the command
`cargo test --locked -p fastgentic --test signed_activation -- --ignored --nocapture`
passed in 365.84 seconds on the test-signed guest with SHA-256
`8710f6d079d0019234ffba7c09733522e45efd9a143d1ba635fa9d06191aeb64`.
The first CLI run was denied because its JSON serializer preserved insertion
order. The fixture now sorts the directory and instruction keys to match
the guest before computing grant digests. Sale and discount each accepted
one of two simultaneous starts. Separate kernel instances checked worker
access, pause, denial of the old generation and resume. These tests use
synthetic observation policies and the guest digest as a fixture pin.
They do not demonstrate application release provenance or model dispatch.

The 42 changed mobile pixels each differed by one RGB level at most.
The documented audited workforce feature set reproduced the failure.

### Enrollment and separation · 26 December 2026

The signed activation and restart test above passed again in 437.58 seconds
after enforcing enrollment and excluding human credentials, with P3 guest
SHA-256 `067159d02c35d3802bce00bcc8f064c85c1d9a103e3be1f775bc28214540a4dc`.
The 24 browser captures matched within the existing tolerance. Independent
review led to additional native assertions after enrollment, including
the right grant carried by the wrong actor, the right actor with the wrong
grant, and a different release with its own matching grant. All 25 enabled
provider tests passed. These results cover authorization only.

### Controller screenshots · 26 December 2026

The browser fixture now uses the preview's synthetic property address.
With Chromium 1255, AXE_CORE and a fresh WORK_SHOTS directory run
`cargo test --locked -p fastgentic-sqlite-provider --features workforce --bin sqlite-provider browser_activation -- --ignored --nocapture`.
Each state has four widths and two themes. The harness now always checks
the [24 references](pc17/activation) and uses the shared 40-pixel limit.
The separate existing inbox test passed all 40 references after the
[approved discount reference update](pc15-5/README.md). The two browser
runs took 3.41 and 5.81 seconds. Both include reconnect, keyboard
interaction, overflow and serious or critical accessibility checks.

| Case control | Desktop | Mobile |
| --- | --- | --- |
| Ready | [Light](pc17/activation/ready-1440-light.png) | [Dark](pc17/activation/ready-390-dark.png) |
| Active | [Dark](pc17/activation/active-1440-dark.png) | [Light](pc17/activation/active-390-light.png) |
| Paused | [Light](pc17/activation/paused-1440-light.png) | [Dark](pc17/activation/paused-390-dark.png) |

The owner accepted these controls in both themes on 26 December 2026.
This covers only the shared inbox control. The [separate worker delivery
test](pc17/worker-delivery.md) passed in 184.82 seconds. Case activation
and delivery are still separate tests. The five-user sale has no live
connection between them yet.

### Advisory reservations · 26 December 2026

At local revision 7ad7284f, the provider passed 28 enabled tests with
two separate browser tests excluded. The new native cases cover competing
workers, a human taking priority, capacity across generations, changed
evidence, clearance revocation, reconciliation and compatibility with an
older database. Formatting, strict Clippy for the provider and signed
test, the source inventory and independent review passed.

Build the SQLite provider with audited-workforce and execution-history
for wasm32-wasip3. Set WORK_BUILD to the absolute Cargo target directory.
Run `cargo test --locked -p fastgentic --test signed_activation signed_advice_reservation_restart -- --ignored --nocapture`.
With nightly 2026-12-05 and WASI SDK 34, the test-signed guest had digest
`6c40aa038eaff40c402644a605ce12e16aecf359f24613fe99d48ee0a7db3a58`.
The test passed in 504.70 seconds including six kernel registrations.
It exercised sale and discount separately, initialized each directory,
activated the case and started human work. A synthetic issuer supplied
an exact grant for each request. After reopening, a different execution
was refused and the original one saw a pending receipt. Referral closed
the slot. Repeating reserve returned closed. No model or human decision
ran in this test.

As specified in [ADR 0076](../adr/0076-delegated-queue.md), the
reservation alone grants no access to a document. The issuer, pinned
originals, real inference, and per-firm submission still require an
integrated test before enabling automatic processing.

### Source binding and older reservations · 26 December 2026

At `f00ac31c` the signed restart command above passed in 390.41 seconds
with guest `bc9ef4dca2c44f5f3606c76713cfafeed0d23d6646589672e213218c0f772af8`.
Both business fixtures use synthetic byte strings hashed separately for
the directory and request. The directory grant binds the source pair to
the current preview. No files were opened by a live agent.

The native test `advice_requires_directory_source_even_with_exact_grant`
rejects either replacement digest with a corresponding valid worker grant.
Independent review found an older ledger without the source table could
no longer reconcile. The correction permits the enrolled controller with
the exact reservation grant to close a slot. The regression test
`older_ledger_allows_reconciliation_only` rejects worker access and a
controller missing that grant. Independent review confirmed the correction.

The audited SQLite, event operator and schedules, and distribution suites
passed 92 tests with 18 ignored in the standard runs. Formatting, source
inventory and strict Clippy passed. Production dispatch still needs the
host to authenticate actual bytes and release identity. No synthetic
grant from these tests is suitable for deployment.

### Published five-user checks on 26 December 2026

Stable macOS CLI 0.5.4, Chromium 1255 and synthetic sale data. Browser tests ran against signed GitHub packages with a fresh home. Each sale opened buyer, seller, estate agent and both conveyancer sessions. The manual document reviews took 205 and 206 ms. With the pinned local Gemma model via Ollama, the buyer finding identified the fee allowance in 6,971 ms and the seller finding identified exclusions in 928 ms. Both required separate human confirmation. The webchat still starts each review on demand.

Use the [installed comparison](PR-PC-15.5.md#installed-gateway-comparison-on-26-december-2026)
for the signed application commits. Run `scripts/demos/webchat-browser.mjs`
against each private session. For assisted review reprepare using
`{"config":{"inference":"ollama"},"secrets":{}}`. A cache-only switch
failed with an OS missing file error before local model preparation.
The pinned GitHub source initialized the model collection using existing
verified Gemma layers. Offline preparation then succeeded. The model
manifest SHA-256 was `a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a`.
These individual timings cannot establish tail latency or unattended intake.

### Signed evidence checks on 26 December 2026

At `6a304ad9`, run the following with WORK_BUILD set as in the
reservation recovery test above.

```sh
cargo test --locked -p fastgentic-policy --test access evidence_on_signed_reservation -- --ignored --nocapture
```

The test passed in 265.45 seconds using SQLite guest
`bc9ef4dca2c44f5f3606c76713cfafeed0d23d6646589672e213218c0f772af8`.
The sale and discount fixtures used synthetic files outside the guest
mount. The operator policy rejected changed original bytes before the
first reservation. After correcting the file the worker reserved the
revision. Deleting the file denied replay. Restoring it returned the
same pending receipt. This exercised a signed direct invocation, so the
application pin identifies the provider. A calling worker needs an
independent dispatch binding. No model received document bytes here.

Independent review identified an unpinned evidence directory. The
correction at `3ce4053b` binds the configured path to the operator floor.
The selection test rejected a different root containing identical bytes
after the selected object was withdrawn. The standard policy suite passed
10 tests with three opt-in skips including the separate test above.
Formatting, strict policy and signed-activation Clippy, native dependency
boundaries, WIT and source pins passed. Use the [operator guide](../operations/authorization.md#require-evidence-for-an-exact-request)
for the immutable mount requirement. Automatic pickup, authenticated
extraction and model input binding remain deployment gates.

### Dispatch binding on 26 December 2026

At `90c6f786`, set WORKER_KIT to the installed assisted project's
`wasm` directory. The test reads only the two digest-checked components.
It signs fixture manifests under a test tenant without file or TCP grants.

```sh
cargo test --locked -p fastgentic-policy --test access packaged_worker_dispatch -- --ignored --nocapture
```

The initial fixture denied the earlier model effect check, so no dispatch
was observed. Allowing only the buyer model effect alongside buyer analyst
invocation reached dispatch. The fixture refused dispatch and evaluated
the resulting kernel Check separately against two signed policies.
The exact passage with £500 passed. Substituting £0 under an otherwise
allowed request failed. The test took 33.68 seconds. The worker SHA-256
was `32126cba10f0ee1b76bb8b95f93f997ebd1a9a18838ed5d7be5f101a12cd2c69`.
The provider SHA-256 was `dd20f956b30a9c7be64ead4427426a0a86706077688eeacfa712aa2ca827a26b`.

The default policy suite passed 11 tests with four opt-in tests skipped.
The separate run above covers one of those four. See the
[dispatch constraint](../operations/authorization.md#bind-an-outbound-json-field).
No model ran in this test. Live activation still requires protected
extraction, an authenticated worker for each firm and policies covering
the actual dispatch requests and denying direct model access.

The extended run of the same command took 32.34 seconds. With the
signed policy installed in the kernel, direct provider invocation failed
even with an invocation scope. The matching request passed dispatch,
then the test withdrew the file. Admission denied the second check before
provider instantiation. The substituted passage failed the first check.
This exercises direct invocation and queued admission. The fixture has
no durable journal, so replay remains a separate gate.

### House-buying SQL grant inventory

With Node 24.18.0, run the following from the repository root.

```sh
node scripts/check-migration-inventory.mjs --statement-callers
node examples/house-buying/portfolio/workspace-entry-check.mjs
node examples/house-buying/portfolio/settlement-check.mjs
node examples/house-buying/portfolio/document-publication-check.mjs
```

All four passed. Of 140 SQL files, 118 are in statement directories.
112 have at least one exact SQL permission in a capability in the same
authoring directory. The command prints the matching JSON files and
capability names. A declared permission alone cannot prove invocation.

Three portfolio probes read the detail queries directly. They passed
entry and revocation, four audited settlement decisions with replay,
and publication atomicity and retry using synthetic data.
The three remaining portfolio files are `settlement_open.sql`,
`settlement_record.sql` and `settlement_receipt.sql`. The current
settlement capabilities grant check, apply and result instead.
PC-17 retains all three pending dynamic loading, packaging and pinned
recovery checks. The 22 files outside statement directories require
separate schema and installer tracing. No retirement is authorized by
this inventory.

### Historical installer and recovery checks on 26 December 2026

Run `node scripts/check-house-migration.mjs` with Node 24.18.0.
The first temporary copy omitted the clearance fixture in
`sdk/tests/fixtures/house-review/plan.sql`. After preserving that path,
ten checks passed without the three unbound settlement statements.
The script only copies tracked inputs into a fresh temporary directory.

| Historical SQL outside statement directories | Checks |
| --- | --- |
| Buyer funding schema and assignments, knowledge review grants | Funding and research review checks |
| Coordinator schema, clearance schema, signing assignments and delivery schema | Clearance fixture with synthetic proof and acknowledgment rows |
| Ten portfolio schema files | Document, publication, review, offer, settlement and entry checks |
| Seller firm schema | Prepare all 16 distinct locally granted seller statements |
| Portal cursor, exchange view and update, assigned case query | Date installer, 256 exchange predicate cases and cursor recovery |

A synthetic assignment returned only the configured case. Rolling back
a date proposal restored sequence one. A committed proposal and its
rejected duplicate left one row and sequence two after reopening.
Restoring the earlier SQLite backup to another file retained both sales,
hid the other case, returned sequence one and contained no proposals.
Foreign key and integrity checks passed.

This covers the 22 non-statement files in the fixture. Full signed
installer and pinned release recovery, historical ownership and live
five-user delivery remain open. The three excluded statements remain
tracked until packaging and historical readers are independently cleared.

The two opt-in provider browser tests passed in 10.00 seconds with
`browser_ -- --ignored --test-threads=1`. The default Playwright
executable 1228 was missing. Set CHROMIUM to the installed Chromium
1255 headless shell, AXE_CORE to the SDK lockfile's axe-core 4.10.3
script and WORK_SHOTS to a new directory. Two discount dark captures
differed by 30 and 26 pixels, within the existing 40-pixel threshold.
No references changed.

### Cross-firm dispatch on 26 December 2026

Repeat the packaged worker command above using the same two WASM digests.
The extended test runs both buyer and seller analyst contracts, each
in its own fixture kernel. The principals are two synthetic agents
delegated by different human identities in the same tenant. It grants
the other agent the same route scopes during the negative test so the
evidence check has to distinguish the identities.

In both directions the other agent reached dispatch and was denied.
The authorized agent passed the first dispatch check with matching text.
Withdrawing the evidence before admission stopped the second check.
Substituting the wrong amount denied both agents at the first check.
A direct provider invocation also failed, and changing only the provider
route failed policy evaluation. The opt-in test took 62.07 seconds.
The default policy suite passed eleven tests and excluded four opt-in tests.
Formatting and strict policy Clippy passed.

This verifies both contracts with fixture signatures, a synthetic passage
and no model credential. It does not test simultaneous sessions, automatic
pickup, real firm credentials, successful inference or journal replay.

### Separate submission authority on 26 December 2026

The extended `evidence_on_signed_reservation` command above passed in
262.95 seconds for both sale and discount. The test now requires guest
`bc9ef4dca2c44f5f3606c76713cfafeed0d23d6646589672e213218c0f772af8`.
It uses three signed policy revisions and unchanged provider grants.

1. Reserve under the first revision. A submission under that same
   reservation-only policy was denied.
2. Authorize one exact synthetic advice digest. Substitution and changed
   extraction bytes were denied. Restoring the extraction returned the same
   pending reservation. The permitted submission and its retry returned
   the same closed receipt.
3. Withdraw submission authority. Replay was denied and the original
   status check still returned the closed receipt.

See [submission authority](../operations/authorization.md#separate-reservation-from-advice-submission).
The test signer stands in for the issuer. The policy changes in memory.
No production issuer, real model response, independent human approval or
live unattended service was exercised.

### Event operator policy selection on 26 December 2026

The trusted event batch executable now checks the operator-selected
[policy floor](../operations/authorization.md#pin-a-policy-across-restarts)
before opening its journal. Run the following with the locked toolchain.

```sh
cargo clippy --locked -p fastgentic-events --bin fastgentic-events --test operator -- -D warnings
cargo test --locked -p fastgentic-events --lib --test operator
```

Strict Clippy, eleven library tests and four operator tests passed.
The separate disk benchmark was excluded. The binary accepted the
current selection and reopened its journal after an authorized upgrade.
It rejected a missing profile or selection, stale and unapproved future
revisions, a corrupted selection, relative and deployment-local paths
and a terminal directory symlink on macOS. Each denied startup left the
new journal path absent. This covers operator batch startup. In-process
rotation, webchat integration and unattended delivery remain separate.

### Shared SDK authorization on 26 December 2026

The source-tree SDK now loads the pinned workspace policy before it
accepts a governed workspace. A temporary signed policy and an actual
resident host allowed inspection and denied replay to a principal with
both event scopes. No model or external route was used. The same fixture
rejected startup without the independent selection and with a corrupted
selection. The event operator suite also checked a stale workspace policy
after rotation and rejected a linked profile and overlap with application
or web roots.

```sh
cargo test --locked -p fastgentic-events --lib --test operator
cargo test --locked -p fastgentic --bin fastgentic --bin fastgentic-travel-demo
```

The first command passed 15 tests and excluded one opt-in benchmark.
The second passed 84 tests and excluded five opt-in tests. Formatting
and strict Clippy on the CLI and event operator passed. These tests cover
policy selection and the host event boundary. Live agent delivery and
integrated browser testing on a governed deployment remain open.

### Finding pending work under an active instruction

The [service procedure](pc17/worker-delivery.md#finding-the-next-eligible-request)
separates discovery from document access, reservation and submission.
The sale and discount fixtures exercise grant copying, capacity and pause.
The workforce SQLite P3 build has SHA-256
`807d5c46eb94b624093db3a19737de3c6c31b0e0cd59c7fbfd7523ea3a9d9fbb`.
Run `cargo test --locked -p fastgentic-sqlite-provider --features workforce --bin sqlite-provider`.
The local run passed 33 tests and skipped two opt-in tests. Live dispatch,
document editing and the five-role settlement rehearsal remain open.

### Policy selection after pickup

The [preparation planner](pc17/worker-delivery.md#planning-preparation-from-discovery)
derives the assignment from the discovered revision. Run
`cargo test --locked -p fastgentic-policy --test access pickup_binds`.
The signed test policy permitted repeat planning of the same request.
It denied a changed actor, tenant, subject, generation, task or revision,
an empty response, a human service substitute and missing application
or input constraints. This tests the operator handoff with synthetic
enrollment data. The prior reservation planner remains available.
Automatic service dispatch and live inference remain unqualified.

### Current document intake

[Replacement procedure](pc17/worker-delivery.md#replacing-the-evidence-for-an-active-subject).
The workforce SQLite provider SHA-256 is
`443b7a9a8c0c8d1cffe88cbafcdce420b9e59b03cd71151a1633dbaf0bd435da`.
The native provider suite passed 34 tests with two opt-in exclusions.
Sale and discount tests covered a substituted source, rollback, replay,
stale reservation rejection and preparation with the new source pair.
These checks use synthetic digests and do not establish live editing.

### One-click analysis in the five-user assisted sale

On 26 December 2026 the portable package test verified 2,046 files and
opened all five roles in Chrome on macOS with local Gemma 3 and four
private Rig bindings. One estate agent action started four signed worker
executions for 18 Willow Avenue. Each firm handled its own document and
the shared memorandum. The browser test compared execution IDs across
pause and resume and checked the review table before human confirmation.
Both conveyancers then used the existing manual analysis and confirmation
path. The local, loopback publication and offline cache checks passed in
250.60 seconds. This was a local test publisher.

The application WASM digest was
`24497d56ac00270a1a8167548fdabc4933c543d6284ed9f4ed6a0a3181737e95`.
The workforce-only P3 test component digest was
`abe07b69f812081af2aea8afa8486500913a8c28ec9117d131792904be2021e3`.
The native provider suite passed 36 tests with two opt-in exclusions.
Two gateway continuation tests passed. The gateway rejects changed plans,
browser aliases, approval grants and changed workforce bytes.

Run the ignored prepare_built_portable_package test with FASTGENTIC_PACKAGE,
FASTGENTIC_DESCRIPTOR and FASTGENTIC_TEST_SETTINGS selecting local Ollama.
Set FASTGENTIC_LOCAL_BROWSER=1 and FASTGENTIC_RETAINED_RUNTIME to the
candidate executable in its runtime tree. CHROMIUM_PATH selects the browser.
FASTGENTIC_TEST_OBJECTS optionally points to a directory containing only the
model layers named by SHA-256. The installer verifies the copied objects.

The signed demo binds a fixed set of synthetic passages at build time.
The status control pauses new work at dispatch boundaries. It cannot cancel
an in-flight inference. The automatic results remain private executions.
Live document intake, revision-aware delivery of those results to the
reviewer and replacement of manual inference still need qualification.

The authenticated factory recipe now declares
`requires_activated_continuations`. Earlier strict recipe readers reject
the unknown field. The candidate compares it with the profile before launch.
The mirror mismatch regression and a rebuilt five-role Chrome run passed
in 0.08 and 222.50 seconds respectively. One private adapter logged an exit
after both human confirmations during the final run. The first run had
no such diagnostic. Both signed activation and advice reservation restart
tests passed in 1,484.63 seconds. These exercise the provider separately.
The browser toggled pause after completion. It did not interrupt active
inference or restart a live five-user session.

### Five-role gateway recovery and document integrity

The assisted fixture now pins both the worker source component and the
published PMD digest for every enrolled start. Private loopback port
allocation changes the compiled component. Comparing its digest directly
with the public WASM failed during the first integrity rehearsal.
The authenticated factory now supplies the per-session digest for each
enrolled component. Startup compares it with the installed route bytes.
Each active start and resume checks the published file again using the
same bounded reader as document delivery. Missing or substituted bytes
suspend dispatch. The fixture checks the synthetic passage at packaging.
This does not establish that a newly uploaded revision has been enrolled.

The earlier private adapter exit diagnostic could occur when the parent
and child received a group interrupt in either order. The supervisor
now allows 100 ms for a matching stop after child exit. A standalone
child exit still fails. The supervisor unit test covers both outcomes.

The rebuilt portable browser test above passed in 289.33 seconds with
2,046 files and the same application WASM digest. The five Chrome tabs
opened twice. After the four analyses completed the controller paused
automation. The test stopped only the gateway, retaining the model
processes and session. On restart the controller saw Resume and the test
verified identical execution IDs and review rows before and after resume.
Both people then recorded their own decisions. No unexpected adapter
exit appeared. This leaves interrupted inference, dynamic intake and
delivery of the automatic results to the reviewers unverified.

Additional checks passed with the following commands.

```sh
cargo test --locked --offline -p fastgentic --bin fastgentic continuations
cargo test --locked --offline -p fastgentic --bin fastgentic adapter_exit_requires
cargo clippy --locked --offline -p fastgentic --bin fastgentic --tests -- -D warnings
node scripts/check-house-migration.mjs
node --test scripts/orchestration/demo-inputs.test.mjs
```

### Delivery of findings to both firms

The signed local test package ran in five Chrome sessions with Gemma 3.
One start scheduled four analyses. After pause, gateway restart and
resume, each stored result still referenced its original execution.
The buyer opened the fee allowance finding in 430 ms and the seller
opened the exclusions finding in 428 ms. These are single observations.
Neither reviewer had model invocation authority. Each independently
recorded a decision through the shared webchat. The package test
finished in 585.78 seconds. The stripped workforce provider SHA-256 was
`14d14c7bc923279f6c1165d8e7843dbeca4c3c974349f11a635c37f98d4d75ae`.

Two earlier attempts timed out when reading required an unrelated
watch grant. The provider now verifies enrollment and checks the read
grant for that tenant, service, recipient and request. The browser run
preceded the additional startup validation of paired grants. Separate
negative tests exercise that validation. This covers four preconfigured
requests. New uploads, interruption during inference and full settlement
remain outside this rehearsal.

### Assigned revision lookup in the assisted publisher

The policy now identifies each document, revision, publication and
question. The synthetic publisher selects the current assigned revision
and constructs the passage directly from its body. It rejects ambiguous
or superseded revisions and rechecks the resulting PMD digest before
publication. The four existing requests produced the same factory SHA-256
`c67ab13ac53ce46fa7fcc222ced474d411762e80437b3ccdb88bdce53f8a4cb3`
and application WASM SHA-256
`30e499b7b0c00c1c527ec1c0649224d320863763ddb00fdeb654bd46ce66d695`
as the five-role rehearsal. All seven tests passed with
`node --test scripts/orchestration/demo-inputs.test.mjs`.
This checks evidence at publication time. Live upload intake remains open.

### Policy checks before discovering work

The [queue read procedure](pc17/worker-delivery.md#checking-a-queue-read-against-installed-policy)
now checks the exact policy bytes against the enrolled firm and the selected
signed service profile before producing an invocation. Sale and discount
tests reject cross-tenant and cross-firm substitutions, generation changes,
a changed queue and revoked policy. Discovery and preparation share the
same release and exact input checks.

`cargo test --locked --offline -p fastgentic-policy` passed 17 tests with
four opt-in skips. Clippy passed for all policy targets. This covers
planning only. The installed gateway still needs authenticated delivery
from new uploads to the active worker queue.

### 27 December 2026 · Enrolled submission pickup

The installed candidate verified 2,035 files. The first browser attempt
stopped on an outdated grant count. The test now compares exact grants.
In the second run, Chrome opened all five participant tabs. Gemma 3
processed the four initial assignments. The buyer uploaded the enrolled
contribution during pause. After a gateway restart the test confirmed the
four original findings, resumed and verified the fifth. A live seller
fixtures upload produced the sixth. Neither assistant recorded a decision.
The two conveyancers separately confirmed their reviews in the shared
webchat. The two finding opens measured 941 ms and 1,677 ms.

The receipt reader checks the current assignment, tenant and publication
before the worker can use enrolled evidence. Unknown files still require
manual review. This run covers the two named synthetic submissions only.
It does not establish autonomous settlement or migration completion.

### 27 December 2026 · Authenticated entry measurements

The installed assisted package test completed in 458.24 seconds, including
local publication, browser work, model calls, gateway restart and offline
verification. This duration is for the entire test. With
`FASTGENTIC_MEASURE_ENTRY=1` set on the installed browser rehearsal
(`cargo test --offline --locked -p fastgentic --bin fastgentic prepare_built_portable_package -- --ignored --nocapture`),
the browser harness issues 30 additional read-only buyer entry calls after a
validated response on each gateway. No failed call is retried in a sample.
The [raw series](pc17/entry-reads.json) includes sequential throughput and
sample variance. Node 24.18.0 used the same authenticated token within each
series. No tokens or business payloads are recorded.

| Assisted gateway | p50 ms | p95 ms | p99 ms |
| --- | ---: | ---: | ---: |
| Initial | 204.85 | 275.75 | 305.37 |
| Restarted | 108.47 | 153.10 | 166.01 |

These include local HTTP, execution and response parsing. Concurrent
qualification work was running on this machine. These observations do not
isolate admission, cached edits or deterministic execution. They cannot
establish a speedup, cold start, container parity or a human-mode result.
All five tabs opened twice. Four initial findings survived pause, the two
enrolled submissions produced their own findings and both human decisions
were recorded.

The manual-mode control used the same CLI and browser harness with the
unassisted package, SHA-256 `614924615dfda05130bc1dcf44105cc802dcee4c95673f7e327711463f008b8d`.
Thirty additional authenticated entry reads had p50 179.97 ms, p95
241.12 ms and p99 252.95 ms. Both firms recorded human reviews.
The manual series is separate in the raw file. The modes ran under
different concurrent loads and are unsuitable for relative speed claims.

The manual rehearsal passed local install, browser review, loopback
publication and offline reuse in 268.25 seconds.

### Scoped sale packages on 27 December 2026

The manual and assisted recipes contain exactly the 32 and 33 statements
respectively named by their SQL provider grants. The recipes previously
included 44 each. The settlement routes use check, apply and result.
The unused open, record and receipt SQL sources were retired. Historical
release artifacts remain unchanged. The inventory now counts 137 PC-17
SQL files including 112 granted statements and three earlier detail
readers retained for compatibility.

`node scripts/check-house-migration.mjs` passed with the retired sources
absent, including entry, publication and settlement against both generations
of detail readers, 256 readiness combinations and snapshot recovery.
`node --test scripts/orchestration/demo-inputs.test.mjs` passed 12 tests.
These checks cover package scope and recovery only.

### Five-session gateway admission on 27 December 2026

During concurrent manual and assisted rehearsals on the scoped packages,
the manual test passed in 478.38 seconds. Two assisted tabs received 429
on presentation and invoke after gateway restart. The browser timed out
waiting for Case overview. A fresh assisted run passed in 547.36 seconds
without a competing rehearsal. Neither result establishes capacity.

The shared gateway now waits up to nine seconds for an authenticated
workspace session to acquire the single execution slot. Other requests
retain the five-second admission bound. Session expiry and logout are
checked again before dispatch. No action is retried. The existing
20-second access-token lifetime and connection limit remain unchanged.

Run `cargo test --locked -p fastgentic --bin fastgentic inspection_tests`
with local socket access. Twelve tests passed in 6.01 seconds, including
five simultaneous sessions behind a six-second hold, denial of a revoked
queued session, expiry, permit recovery and the ordinary five-second
timeout. The initial sandbox denied a local socket. The rebuilt development
CLI SHA-256 is `d972500af69a643d9041c4789036eaa7eca8113638d264fef5fdfe6ba87b5e90`.
The controlled hold tests admission only. Longer queues can still return
429 and expired sessions require reauthentication.

Review of the first fix identified the 190-second SDK artifact deadline
and a schedule-control race during request body receipt. The final queue
limit leaves 180 seconds for dispatch and one second of margin, excluding
transport overhead. Schedule controls now recheck the session after
loading the host. The revised CLI SHA-256 is
`70092db3248852e69852e8e1b5ae53fb6bc82d0d28ca5501afd892acdee532ac`.
`cargo test --locked -p fastgentic --bin fastgentic sdk_server:: -- --include-ignored`
passed all 22 tests in 31.67 seconds including the installed P3 SQLite
migration and invitation gate. Formatting and CLI Clippy passed.

The nine-second build passed overlapping manual and assisted
`prepare_built_portable_package --ignored --nocapture` rehearsals with
`FASTGENTIC_LOCAL_BROWSER=1`, Chrome and the retained runtime above.
The manual run finished in 208.56 seconds. Assisted mode with local
Gemma 3 finished in 671.74 seconds. All five tabs reopened after restart,
four findings persisted, queued and live submissions produced findings,
and each firm recorded its own human confirmation. Neither log showed
a 429. Both matched local, loopback and offline installation. These
durations include setup and Chrome helper shutdown. They do not measure
capacity or qualify other document types.

A macOS Chrome crash reporter and updater inherited the test process
stderr socket after Chrome closed. The standalone browser checks now
allow normal shutdown first, then preserve the current exit status when
only pipes and terminal handles remain. A child-process regression
preserved exit status 7. Independent review caught the missing helper
in isolated tooling. The public smoke copy list and workflow trigger now
include it. The local distribution suite passed 58 tests and skipped 13
environment-specific checks. Public acceptance still needs a published run.

## Installed sale rehearsal

On 27 December 2026 the owner selected synthetic assignments for local
qualification and retained the legacy paths for real data. No ownership
is inferred. The same signed workspace fixture supplies the buyer, seller,
estate agent and two conveyancers. The assisted case adds private model
and worker identities. The JavaScript SHA-256 in both packages was
`81009108b8b4471b2f3640dd25018bfac8024b40b6b567da2be339c97ebfc3a6`.
The HTML shells differ by the assisted workspace's authorised queue
declaration. The manual application SHA-256 was
`614924615dfda05130bc1dcf44105cc802dcee4c95673f7e327711463f008b8d`
and the assisted application SHA-256 was
`30e499b7b0c00c1c527ec1c0649224d320863763ddb00fdeb654bd46ce66d695`.

From the repository root, supply the matching local package directory,
CLI with its installed providers and Chrome executable. For the assisted
case also supply the qualified model objects and test settings. The
installer creates a disposable workspace. Do not use a real sale.

```sh
export FASTGENTIC_LOCAL_BROWSER=1 FASTGENTIC_COMPLETE_SALE=1
export FASTGENTIC_PACKAGE FASTGENTIC_RETAINED_RUNTIME CHROMIUM_PATH
export FASTGENTIC_DESCRIPTOR="$PWD/examples/house-buying/demo.json"
cargo test --offline --locked -p fastgentic --bin fastgentic \
  prepare_built_portable_package -- --ignored --nocapture
export FASTGENTIC_DESCRIPTOR="$PWD/examples/house-buying-assisted/demo.json"
export FASTGENTIC_PACKAGE="$ASSISTED_PACKAGE"
export FASTGENTIC_TEST_OBJECTS FASTGENTIC_TEST_SETTINGS
cargo test --offline --locked -p fastgentic --bin fastgentic \
  prepare_built_portable_package -- --ignored --nocapture
```

Each browser decision uses a signed offer. The harness verifies that
both firms have confirmed their document reviews before proceeding,
the first party's consent cannot accept the price alone and the second
creates exactly one event. Both firms compare the downloaded original
and reviewed bytes and independently sign DOCX and PMD revisions.
The separate receiver supplies two acknowledgements. The final audit
verifies the signatures, evidence links, five clearance decisions, four
settlement events, calendar, integrity and journal counts using only
read-only database connections. Funding is simulated. This does not prove
live source-of-funds checks or automated legal authority.

The initial complete manual run passed in 772.59 seconds with 520
completed executions and 593 receipted effects. The earlier 208/275
comparison used another workload. The new run opens five authenticated
sessions, exercises firm review and consent, reloads the signed workspace
for each signer and clearance action, and verifies the final event trail.
The counts measure the whole test, including reads. They cannot support
a per-operation performance claim.

A separate overloaded manual start logged HTTP 422 on the transition
stream and timed out. The journal had a separate five-second wait mapping
admission failures to invalid queries. It now shares the authenticated
workspace gate and distinguishes unavailable capacity from rejected
queries. A regression verifies HTTP 429 and release of the observation
slot. The CLI and Travel suites passed 92 tests with five opt-in cases
excluded. The Rig setup fixture now resolves both advisers through
declared dependencies. The previous fixture assumed an obsolete name
and failed GitHub's Rust check.

### Local synthetic sale results

The development CLI SHA-256 was
`adeb2e07f32df29c75ce8f056cc985ee6e6dbd029f692faa06deae5a42adb6cb`.
Both installed runs reached simulated registration with five participants,
authorised decisions and verified DOCX and PMD delivery receipts.

| Run | Whole rehearsal | Completed executions | Effects with receipts |
| --- | ---: | ---: | ---: |
| Manual | 610.35 s | 520 | 593 |
| Assisted with local Gemma 3 | 561.97 s | 634 | 711 |

An earlier assisted rehearsal did not observe the PMD acknowledgement
at the first check. The test now waits up to 45 seconds for a committed
receipt without repeating the approval or delivery. The fresh run passed.
This does not establish why the earlier acknowledgement was missing.
These timings include browser actions and do not measure cold startup.

### CLI 0.5.5 candidate on 27 December 2026

The e75943b2 development CLI SHA-256 was
`257722a6a5971bdb4f286141b020fd3bcd752d8690c066093c86e16740c76ec6`.
The installed browser rehearsal above passed for manual 0.5.4 and
assisted 0.5.6 with fresh synthetic sessions and verified DOCX and PMD
receipts. The assisted application SHA-256 was
`1486ac84bcb89f22edae47c7db27d9760ed5e1a8a439efe24f9e20bf24cf0178`.
The manual application digest was unchanged.

| Mode | Whole run | Completed executions | Receipted effects |
| --- | ---: | ---: | ---: |
| Manual with 30 extra entry reads | 301.00 s | 550 | 623 |
| Assisted with Gemma 3 | 594.92 s | 633 | 710 |
| Assisted with 30 extra reads before and after restart | 397.99 s | 693 | 770 |

Set `FASTGENTIC_MEASURE_ENTRY=1` to collect 30 authenticated portfolio
reads after entry. The [samples](pc17-entry-055.json) include a separate
assisted rehearsal. These timings include local HTTP and execution.
They do not isolate admission or deterministic compute, and do not
establish cold-start performance. Other rehearsals shared the machine.

### Fictional five-participant sale

The owner approved the desktop and mobile prototype for one start, a live
activity view and no further participant clicks. Approval covers simulated
client instructions, disposable signatures and escalation on conflicting
evidence. It does not confer authority for live transactions or constitute
final visual review.

The signed assisted package carries an explicit synthetic scenario. Each
tab stays on its own invitation. The local fixture client reads the current
server-authorised task and submits its live presentation reference. The
model workers have no signature or decision grants. The read-only findings
flows use the same private evidence bindings as the existing review flow.
The manual package has no scenario. A separate synthetic inventory test
exercises the generic participant with an unrelated offer.

The browser coordinates a single bounded session. Closing tabs, losing a
response or changing the fixture can require manual recovery. An existing
session must be inspected before anyone retries an effect. Real clients,
funds and registry connections are outside the simulation.

### Assisted sale 0.5.8 qualification

The fictional buyer supplies a revision-2 declaration for £102,000 in
savings and a £25,000 non-repayable gift. The signed findings flow binds
the exact publication, buyer instructions and amounts. Its arithmetic
check covers the £625,000 price, £2,000 fees and £500,000 mortgage. The
model reads the submitted passage. The synthetic participant requires
positive findings and a deterministic match before it advances. This
fixture does not establish independent donor verification.

Run `cargo test --locked -p fastgentic-events --test scoped_flows`.
All eleven tests passed, including altered funding amounts. The browser
audit checks six finding receipts, scoped document versions, both
submissions and the settlement totals. Local browser attempts included
sign-in timeouts and a stop at the buyer finding. The PR builds the package.
The full browser audit requires a 16 GiB local host or the protected Rig
workflow on main. Keep legacy support while
live research, migration and matched container performance remain open.

### Protected five-user run on 28 December 2026

[The first protected run](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/52241002701)
stopped after two uploads. The signed 13-step buyer flow needs 12 resumes.
The simulation client allowed eight. At c5efd704 it allows 16 and preserves
the execution and revision on every resume. The new unrelated supply test
failed before the change. All four tests in
`node --test sdk/tests/synthetic-step.test.mjs` passed after it.

[Protected qualification](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/52252205040/job/161587353751)
verified five tabs and one start through all 21 steps, six private findings,
document revisions, the synthetic gift, authorised decisions and registration.
The first working state to completion took 13.932 s excluding startup.
The audit reported 161 completed executions and 246 receipted effects.
The historical 208/275 trace used a different journey. The simulation
automates participant interactions and checks private findings, so these
counts alone cannot establish a speedup or equivalent workloads.

- DOCX SHA-256 `cbcc6a5e957affd2b7ec345952e16f122c16e7a609c618cb0a65a9f739174401`
- PMD SHA-256 `632484f204de549b9a4d8a58b7ff39cf88cb01c331a357e8a32a9f1b4f503058`

The qualification receipt was sealed. The working simulation still needs
final visual acceptance. Keep the previous signed package for rollback.

### Two human participants · 28 December 2026

The owner approved the interactive prototype for a buyer and seller with
an automated estate agent and two conveyancers. The 0.5.9 demo candidate
retains the separate hands-free route and CLI 0.5.5. The additional role
prompts are signed flows with actor-specific invocation and delivery scopes.
The browser orders these fictional steps. It cannot change the signed
offer, confirm payment, sign a different revision or release keys by
broadcasting a progress message.

The browser fixture checks that only the intended client sees each
decision. The local signed-package rehearsal took the removal branch,
requested that the shed stay, obtained the seller's agreement and submitted
the matching document. A gateway restart preserved registration. The
independent audit verified six private findings, the two offer decisions,
separate client consents, both delivery receipts and registration. The
first run took 263.17 seconds including setup, audit and cache verification.
It used the local test publisher and Gemma 3 on macOS arm64.

To exercise both modes, use the installed-package harness with
`FASTGENTIC_COMPLETE_SALE=1` and set `FASTGENTIC_TEST_INTERACTIVE=1`
or `0` in separate fresh sessions. Run `npm --prefix sdk test`,
`node scripts/check-house-migration.mjs` and
`node scripts/check-migration-inventory.mjs` for the shared controls.

All fixture text and browser progress are synthetic. Client grants and
receipts remain separate. Only the assigned UI displays the funding prompt,
but the fictional examples are packaged together. Never put real private
financial data in the scenario. Withholding authority pauses this simulation
without submitting consent. An agreed exclusion requires a revised signed
fixture before completion. Closing a tab can require manual recovery.
Keep 0.5.8 available for rollback. Final visual acceptance and production
publication are separate from local qualification.

### H1 · Historical sale acceptance cross-check, 28 December 2026

At cleanup base dc0e1afb, `gh pr view 79 --json state,headRefOid,mergedAt,mergeCommit,title`
reported [#79](https://github.com/profitgrowinginnovator/fastgentic/pull/79)
open with head `12b1cc900ca4fd14037fbb5a0098d504eadb6fad7ed4f8ee501b15550047f962`
and no merge. Its [last diagnostic](https://github.com/profitgrowinginnovator/fastgentic/blob/12b1cc900ca4fd14037fbb5a0098d504eadb6fad7ed4f8ee501b15550047f962/docs/evidence/PR-RD-14.md)
found zero participant rows after two instruction downloads. A second host
reading assigned_case encountered exclusive ownership until the gateway
stopped. The six-runner build produced candidate hashes only. The current
engine source is e75943b20ad0a7335e8dd8ec22e7fdf252dd0a091ea371541408a0e24ae59b0f.
Do not replace those pins or infer parity from that repair branch.

Run `node scripts/check-migration-inventory.mjs --house-dispositions` with
Node 24.18.0. After the normal recovery checks, each tab-separated row
identifies the baseline file, disposition and callers or replacements.
The first reconciliation omitted 20 schema rows and failed its coverage
check. Including both historical kinds produced 140 unique dispositions.
112 have exact local grants, three have checked direct probes, 22 have
historical discovery roots and three are retired with approved replacements.
Historical discovery includes 20 schemas and two statements outside statement
directories. It does not establish that every reference is current. Retain
all 137 live files pending reviewed parity. See the historical installer
checks above and [H9–H20](../cleanup/completion.md#pc-17-domain-work).

| RD-14 and repair obligation | Evidence retained | Remaining acceptance |
|---|---|---|
| One launch, five isolated perspectives and shared webchat | [Installed controls](../cleanup/README.md#installed-synthetic-journeys), five tabs per sale | H2, H3, H22–H23 for fallback, denial, mobile and owner review |
| Offer, terms, independent firms and private gift declaration | Assisted 0.5.8 arithmetic and 0.5.9 client decisions | H4, H7, H15. Reproduce two enrolled instructions under one gateway owner and require the correct private assignment after restart. |
| Original DOCX, PMD, revision signatures, peer delivery and countersignature | Protected run hashes above and local receipt checks | H5–H6, H17. Verify signed A2A handoff and stale rejection on both sides of the journal boundary. |
| Local inference, RAG and reserved human authority | 0.5.6 local model, six findings, [worker delivery](pc17/worker-delivery.md) | S7, H4, H7. Prove exact passage binding and new work without a controlling browser tab. |
| Fraud hold, conflicting dates, withdrawal, funds, settlement, keys and registration | Existing coordinator probes and complete synthetic sale audits | H3, H8–H16, H21 for failed writes, role parity, one settlement and auditable completion |
| Waiting v1, concurrent v2, JSON approval and presentation change | Activation fixture and prior release rehearsals | H18–H19. Include an additional approval and catalogue component, verify uninterrupted old wait and rollback. |
| Independent organisations and removal of worker, portal and relay | Portal cursor and federation probes | H20, X1–X2. Keep nonportable historical readers and signed data until independently cleared. |

For H18 use the prior manual 0.5.4 and assisted 0.5.6 walkthroughs above,
retain assisted 0.5.8 for rollback and compare 0.5.9 separately. Use the
recorded application hashes and authenticated installation metadata to
distinguish releases. Current installed control pins are in
[installed.jsonl](../cleanup/installed.jsonl). No real client data was used.

### Unattended document intake · 29 December 2026

[Installed service intake](../cleanup/qualification.md#h4--service-pickup-without-participant-tabs--29-december)
ran without browser participants. [Independent worker revocation](../cleanup/qualification.md#h4-and-s4--worker-revocation-after-restart)
ran at the provider boundary. Human review records stayed unchanged during
the installed run. The full synthetic workflow still coordinates browser tabs.

### Five-party decision ownership on the 0.5.6 candidate · 30 December

On macOS arm64, compile the release CLI and use the installed sale
rehearsal above with FASTGENTIC_COMPLETE_SALE=1 for both fresh packages
and FASTGENTIC_TEST_INTERACTIVE=1 for assisted. The local CLI SHA-256 was
`34682588e968cb2c34f4775add751bac555e31fc86371b9d0ee5d78556a1d32c`.
Manual application SHA-256 was
`614924615dfda05130bc1dcf44105cc802dcee4c95673f7e327711463f008b8d`
and assisted was
`e38db4e92bb36b84813c5d0a66316da012a25f42abf82c4ed3d3dd8ab1fd82eb`.

Read-only local journal observations for one completed case per mode
give the following execution and receipt counts.

| Principal | Manual executions | Manual receipts | Assisted executions | Assisted receipts |
|---|---:|---:|---:|---:|
| Buyer | 47 | 53 | 46 | 50 |
| Seller | 51 | 57 | 48 | 52 |
| Estate agent | 51 | 54 | 38 | 41 |
| Buyer conveyancer | 253 | 283 | 65 | 101 |
| Seller conveyancer | 119 | 147 | 56 | 88 |
| Buyer service and receipt identity | 0 | 0 | 7 | 7 |
| Seller service and receipt identity | 0 | 0 | 7 | 7 |
| Total | 521 | 594 | 267 | 346 |

The 254 execution difference includes 139 additional document reads in
manual mode. The historic 208/275 control counts a different workload.
Do not interpret totals as a required number of legal decisions. The
prepared journal audit now checks the actual actors, completion, receipt
coverage and exact counts for 17 core actions across 12 routes. Both
runs checked buyer and seller consent, review by each firm, two signatures
and countersignatures, clearance, simulated funds, completion, keys and
registration. The assisted audit also verified six private findings and
the synthetic contribution.

An initial assisted run stopped after the seller requested to take the
shed. The cause remains unknown. Two fresh sessions on identical package
bytes reached registration. No interrupted effect was resubmitted.

### Assisted intake continuity · 30 December 2026

On macOS arm64 the browserless H4 test passed in 93.83 seconds with
the local 0.5.6 candidate and assisted application SHA-256
`e38db4e92bb36b84813c5d0a66316da012a25f42abf82c4ed3d3dd8ab1fd82eb`.
Run `installed_service_pickup_without_browser --ignored --nocapture`
with the [installed H4 settings](../cleanup/qualification.md#h4--service-pickup-without-participant-tabs--29-december).

The test fingerprints each completed intake record together with its
finding request, binding and reply. All four original pairs survived
pause and gateway restart. The queued buyer document and a later seller
document each added one pair. All six survived the final pause. Human
document decisions stayed unchanged. Local, loopback and offline package
checks agreed. This covers one synthetic installation. Cross-version
sale migration and rollback remain separate checks.

### H18 · Portfolio document references and pending review · 30 December 2026

Node 24.18.0 passed `node scripts/check-migration-inventory.mjs` and
`node scripts/check-portfolio-upgrade.mjs --retain-synthetic`. On each
of three historical schemas the test seeded 28 synthetic matters. It
used the original and reviewed signing PMDs as distinct revisions, with
separate buyer and seller grants. The asset reader checked digest, size
and denied reads before upgrade, during interruption, after replay and
on rollback. Revoking the buyer assignment removed access. On schemas
with reviews the historical buyer review survived and the seller alone
kept the current pending review. The oldest schema gained no reviews.

Read-only SQLite inspection confirmed integrity, two asset references
and zero new price votes per retained copy. The oldest copy had SHA-256
`48e052b8e6fa9f614912f94b8a42c78d47c348a2fb857006a847a86aa72df054`.
The two with reviews both had
`29108528624d7ad34ed931b227cf64cd691e61eac851d546539fe2286a6d5894`.
These are fixture references. This test does not transfer attachment
blobs, signature keys or live execution journals between releases.

### H18 · Reopened signed sale records · 30 December 2026

Run the prepared 0.5.6 candidate rehearsals above with
`FASTGENTIC_COMPLETE_SALE=1`. The audit opens the synthetic source
databases read-only. For each store it takes a SQLite backup in a private
temporary directory, reopens it read-only, checks integrity and foreign
keys and compares ordered rows. It removes the copy after inspection.

The manual run took 217.92 s with 520 completed executions and 593 effect
receipts. Assisted took 214.51 s with 259 and 336. Both verified the same
17 assigned decisions. DOCX and PMD signatures, countersignatures and
delivery acknowledgements verified again from each reopened business
database against the original fixture documents and receiver evidence.
The execution, effect, event, outbox and timer comparisons passed for both
journals. Local install, loopback publication and offline cache matched.

After assisted restart the seller, estate agent and seller conveyancer
logged HTTP 401 on invoke. All five tabs reached the case overview without
intervention. The cause was not established. These are separate completed
store snapshots, not a coordinated restore of a live wait or an import
of historical identities. The receiver remained on its original store.

### H18 · Concurrent installed sales across rollback · 30 December 2026

On macOS arm64 use the installed 0.5.6 candidate with the original
house-buying and house-buying-assisted demo descriptors. Build a second
package for each via scripts/demos/webchat.mjs in fresh directories.
In a scratch webchat.json next to copies of demo.json and launch.json,
point applications.portfolio (manual) or applications.workers (assisted)
at a copy with only the version changed. Keep the original descriptor
and the same SDK, CLI, registry and providers. Use the H4 model cache
and interactive settings for assisted. Set FASTGENTIC_PACKAGE and
FASTGENTIC_NEXT_PACKAGE to the original and revised package directories,
FASTGENTIC_DESCRIPTOR to the original descriptor, and
FASTGENTIC_RETAINED_RUNTIME to the installed CLI. Run each separately.

```sh
cargo test --locked -p fastgentic --bin fastgentic concurrent_portable_upgrade_and_pinned_rollback -- --ignored --nocapture
```

Manual portfolio 0.9.0 → 0.9.1 took 99.72 s. The independent SDK client
opened one pending document review per firm on each installation. The
older session resumed after the upgrade. A stale publication was rejected
and explicit cache rollback restored the earlier default. The newer
session then resumed. All four decisions completed on the original
execution IDs and digests
`614924615dfda05130bc1dcf44105cc802dcee4c95673f7e327711463f008b8d`
and `2969a41b3d0f8effd631d88ae691159521893a2d759084bc10bb21485f4b0746`.

Assisted worker 1.2.0 → 1.2.1 took 157.14 s. An initial assertion failed
because private endpoint binding changes the worker component. The test
now checks the installed recipe hash against the authenticated package,
links its root to the composition and hashes the resulting session WASM.
The source and session pairs in this run were

| Source | Session |
|---|---|
| `e38db4e92bb36b84813c5d0a66316da012a25f42abf82c4ed3d3dd8ab1fd82eb` | `49008e879f3a86ab3f10ef4cab461e8a616d63a9140760d5783efa47f6598253` |
| `5cfea817bef1d0bb5b602a71e9752186799e2c1b133d57ca5706501911f8bf97` | `9ea59a4a02d8577f99d4baa8e4a91e31cecf44d595ec09d581e21a2e604bb80a` |

On each version four findings survived pause. A queued buyer document
and a new seller document brought each to six under its own worker.
Human decisions stayed unchanged. All four packages shared app.js SHA-256
`bc4580585c632012571a395b354bc1c77a4dd081d7ab0273464416f74a193056`.
These are synthetic publisher tests with version-only changes. They
do not establish a live schema change or migration of customer data.

### H5 · Negative receipt audit · 30 December 2026

Rerun both installed 0.5.6 journeys as in H18 with
`FASTGENTIC_COMPLETE_SALE=1`. Manual passed in 170.57 s (521 executions,
594 receipts), assisted in 139.69 s (266 executions, 343 receipts).
The independent audit verified the reopened DOCX and PMD approvals
and countersignatures, then rejected seven in-memory substitutions per
format per journey. These were an approval from the other document,
the author proof in place of the peer, another tenant, a duplicate
signer, a different original hash, a different reviewed hash and changed
signed content with a recomputed outer checksum. No keys or source
records were changed. These negative cases test the offline verifier.
They do not simulate revocation or a live claim race.

### H5 · Live review races and session revocation · 30 December 2026

The installed manual H18 command above passed in 103.11 s on 0.5.6.
For each of the two firms in each installation, the opposite firm could
neither read the pending offer nor use its action reference. The owner
retained the same offer. After package switch, logout closed the live
execution stream. Reusing that session failed with HTTP 401. The other
session remained authenticated and the owner reopened the stream with
fresh credentials. Two authorised submissions raced for each review.
Exactly one won, the loser returned HTTP 422 and a deliberate replay
after completion returned HTTP 422. All four pinned executions completed.

This exercises session revocation and document review actions. It does
not revoke a signing key or authorise replay of external effects.

### H3 · Revised price across upgrade and rollback · 30 December 2026

The manual H18 rehearsal now leaves buyer and seller decisions pending
alongside the two firm reviews in each session. Run once with
FASTGENTIC_TEST_DECLINE unset and once with FASTGENTIC_TEST_DECLINE=1.
Both runs used the installed 0.5.6 candidate and the two manual digests
above. Both completed eight pinned executions. Each action had a single
winner under concurrent submission. Reusing either price choice after
completion failed with HTTP 422. Each owner also passed the logout and
cross-participant checks above.

With two acceptances (89.11 s), each database recorded two assigned votes,
one acceptance event for revision 2 and the accepted price of £625,000.
With buyer acceptance and seller decline (92.66 s), each database recorded
two votes and one decline event for revision 2. Revision 1 remained
accepted at £635,000. The votes were sequential between parties. The race
was between two submissions for the same participant and revision.

### H5–H6 · Installed delivery authority · 30 December 2026

The H18 complete-sale commands now run house-delivery-access.mjs on
each prepared installation before auditing the receipts. On macOS arm64
the 0.5.6 candidate passed manual (223.80 s) and assisted (162.67 s).
Each run authenticated five separate human invitations. Each rejected
52 calls outside the role grants with HTTP 403, including direct receipt
delivery, signing for the opposite firm, and unauthorised settlement,
completion, key release and registration. The transport invitation was
refused at interactive sign-in with HTTP 401. The earlier private fixture
still tests the enrolled delegate separately. These checks do not simulate
a receiver crash. Both installed runs verified registration, receipts and
the offline cache.

### H19 · Additional price confirmation across rollback · 30 December 2026

Use the manual H18 environment above and a fresh scratch directory. With
the installed 0.5.6 candidate and FASTGENTIC_RELEASE_LIB configured, run

```sh
node sdk/tests/house-upgrade-fixture.mjs target/h19a
export FASTGENTIC_NEXT_PACKAGE="$PWD/target/h19a/app"
export FASTGENTIC_TEST_PRICE_CHECK=1
cargo test --locked -p fastgentic --bin fastgentic concurrent_portable_upgrade_and_pinned_rollback -- --ignored --nocapture
```

On macOS arm64 the existing H18 test executable passed in 112.18 seconds.
The original 0.9.0 portfolio retained four waits at
`614924615dfda05130bc1dcf44105cc802dcee4c95673f7e327711463f008b8d`.
The test-only 0.10.0 portfolio retained four at
`171e23edda3d1210bebbea9ecc0884842bf56eac4608c1a6be8cf0e18be1bec5`.
The JSON fixture adds a checked field, subscription, price checklist row
and confirmation action. Only the two clients gain the new delivery scope
in the unsigned recipe before publication. Old clients decided directly
after upgrade. After rollback each new client had to confirm details
before the decision actions appeared. Replaying that confirmation failed.
Each sale recorded one accepted outcome despite competing submissions.

This tests signed manual installations through the SDK. It does not prove
visual acceptance, a persisted business schema change, simultaneous
assisted operation or an independent organisation. No shipped demo changed.

The follow-up check `node sdk/tests/house-upgrade-assets.mjs` with the
same package variables verified all three service definitions, app.js
(`bc4580585c632012571a395b354bc1c77a4dd081d7ab0273464416f74a193056`)
and index.html
(`4106ed095c4b597c31c3deb16d3d66986415ede6fe527956d3e7bcd4095ad307`).
A modified scratch copy of app.js failed comparison. The retained SDK
client now runs this check automatically for the price confirmation test.

### H19 · Simultaneous assisted and manual installations

30 December 2026, macOS arm64, installed 0.5.6 candidate. Use the H18
assisted and H19 manual environments in separate processes with separate
package variables. Set FASTGENTIC_TEST_OVERLAP to the absolute path of
one fresh private temporary directory in the assisted process. Start its
concurrent_portable_upgrade_and_pinned_rollback test first. Wait for
`ready` in that directory. Run the complete H19 manual test with
FASTGENTIC_TEST_PRICE_CHECK=1. Only after successful exit create an
empty `completed` file in that directory. Wait for assisted exit too.
Discard the directory after each pair. The assisted client times out if
manual never finishes. Neither marker carries session data.

Manual passed in 128.58 s, with eight pinned executions, new confirmations,
stale action denial, stale publication rejection and explicit rollback.
The paused assisted gateway stayed live and answered authenticated entry
before and after that interval. Four finding fingerprints and the human
decision count remained unchanged. The queued contribution was handled
on resume. Assisted passed in 337.28 s including the manual interval.
Each installed worker version resumed four original executions and
finished with six verified pins, including a new seller submission.
The signed worker sources were
`e38db4e92bb36b84813c5d0a66316da012a25f42abf82c4ed3d3dd8ab1fd82eb`
and `5cfea817bef1d0bb5b602a71e9752186799e2c1b133d57ca5706501911f8bf97`.
This covers overlapping independent installations with real local inference.
It does not migrate business rows between the two sales.

### H20 · Historical launcher scope and receiver isolation · 30 December 2026

At 2d9a68e6 removed the short tour, including its early exit before
negotiation. The full compatibility run and owned-session recovery remain.
The installed manual and assisted packages use neither launcher branch.
The migration ledger records the changed historical reader. The original
SQL reader and prior data are unmodified. Six tests passed with
`node --test sdk/tests/house-legacy-launch.test.mjs scripts/orchestration/retirements.test.mjs`.
Both `node scripts/check-house-migration.mjs` and
`node scripts/check-migration-inventory.mjs` passed, including rollback
of three historical projections with 28 synthetic matters each.

PC-17 H9–H17 retains 137 SQL files, including 112 with live grants.
PC-17 H20 owns the remaining portal, federation and worker callers until
the flagship handoffs, original credentials, manual carrier and historical
cursor recovery pass against their replacements. The protected legacy
installation and operator data have not been removed.

At 71bbc85b run the installed full sale with FASTGENTIC_COMPLETE_SALE=1,
FASTGENTIC_TEST_PACKAGED_GUESTS=1, FASTGENTIC_RELEASE_LIB set to the
qualified macOS arm64 library directory, FASTGENTIC_RETAINED_RUNTIME set
to the installed CLI, and the H18 package and descriptor for each mode.
Use the paired H4 model settings for assisted. Run

```sh
cargo test --locked -p fastgentic --bin fastgentic prepare_built_portable_package -- --ignored --nocapture
FASTGENTIC_TEST_PACKAGED_GUESTS=1 node sdk/tests/receiver-recovery.mjs "$FASTGENTIC_RETAINED_RUNTIME" "$FASTGENTIC_RELEASE_LIB/fastgentic-compiler" target/webchat-providers
```

The second command uses synthetic invoice vectors. The first uses real
signed approvals from the synthetic sale read-only. A fresh loopback
receiver runs in its own process with a new key, release, deployment,
inbox and state store. The sender holds its own secret. The receiver
enrolment uses a public transport key and token hash. The test discards
replies after durable delivery, stops the receiver normally, restarts
and checks the identical persisted acknowledgements for DOCX and PMD.
Invalid credentials must return 403 without writing an inbox entry.
Changed message IDs must fail. This does not test a crash mid-write or
independently operated external infrastructure.

An incompatible local wasm-tools failed to parse the embedded component.
The packaged test now selects the qualified compiler tools. The initial
denial assertion expected 401. The actual A2A response was 403 in both
the invoice and sale tests. The corrected invoice control and fresh
manual run passed. Manual took 250.91 s with 521 completed executions
and 594 receipts.

Assisted passed in 274.55 s with 264 completed executions and 343 receipts.
The buyer, estate agent and seller conveyancer initially logged 401
on invoke. All reached their assigned sessions without intervention.
The two-execution difference from the previous 266/343 observation is
unexplained. Both modes passed registration, one decision per assignment,
receiver reconciliation, local publication and offline cache comparisons.
These are functional observations only.

### H8–H9 · Atomic handoff and scoped portfolio import · 30 December 2026

Apple Silicon macOS, Rust 1.97.0, Node 24.18.0, SQLite guest SHA-256
`cec456455924b006a9b055799f29c38ee0ad797af3b367428ecbec3c93727ec7`.
Use a private worktree. Place the same packaged webchat guest at
`target/webchat-providers/sqlite.wasm` and the H8 test location
`target/pc155-guests/wasm32-wasip3/release/sqlite-provider.wasm`.

```sh
cargo test --locked --offline -j2 -p fastgentic-compiler --test records_catalog -- --ignored --exact case_membership_and_active_uniqueness sqlite_reservation_and_history --nocapture --test-threads=1
cargo test --locked --offline -j2 -p fastgentic-compiler --test records_catalog portfolio:: -- --ignored --nocapture
cargo fmt --all --check
cargo clippy --offline --locked -j2 -p fastgentic-compiler --test records_catalog -- -D warnings
```

The two H8 tests passed in 255.58 s. Closing an active assignment and
inserting a duplicate successor failed atomically. Logical SQLite dumps
including audit remained unchanged. A valid successor committed both
changes in one ordered outbox receipt. Replay and stale transfer left
the committed state intact. PostgreSQL was not exercised here.

The H9 test passed in 368.54 s. All three historical detail schemas
returned identical pages of 25 and 3 synthetic matters. Only local/firm
was mapped to the test principal acme/alice. After seven records the
provider reopened, replayed the first batch and completed the import.
A partial snapshot required restart. The complete snapshot paged across
a second reopen. Another actor saw no rows and could not reuse the token.
An altered replay failed. Each original file remained byte-identical.
This covers the list projection only. Live assignment changes, revocation,
detail and price decisions still depend on the existing SQL path.

### H21 · Execution counts by operation

Repeated the installed assisted H20 sale twice using identical packages
and interactive client decisions. The first run took 288.06 s (266/343),
the second 243.09 s (267/346). Comparing the sorted `Sale route` lines
showed only buyer_findings changed from one invocation with three receipts
to two with six. The flow reads three private workforce findings. All
other operation counts matched. Both passed receipt reconciliation,
registration and offline verification. The second run additionally checked
the owner and exact count of four human instructions with zero provider
effects. The older 264/343 run lacks per-route totals and remains unexplained.

### H9 · Private entry, detail and pending price snapshot

With the same packaged provider, the following additional test passed in
98.43 s. Workspace formatting and records_catalog Clippy also passed.

```sh
cargo test --locked --offline -j2 -p fastgentic-compiler --test records_catalog portfolio::private_entry -- --ignored --nocapture
```

The offline reader compared buyer and seller entry and detail across all
three synthetic migration copies. It preserved the accepted £625,000 price,
revision 2 proposed price of £620,000 and seller-only contract request.
The synthetic local buyer and seller map to their respective test actors
in acme. Each has a separate finalized snapshot under the same sale ID and
request ID. Reopening the signed provider, replaying the import and reading
each snapshot returned the same 19 fields. The first run checked a missing second sale. After review the test
also imported sale-1 for the synthetic firm. The firm successfully read
that sale after restart. Neither client could read it, and the unassigned
actor could not read sale-0. The target
dump was unchanged on replay and all source file bytes matched. No action
grant was imported. This is archival readback, not live task authorization.

### H10 · Historical document and review visibility

Using the H9 provider and toolchain, the three portfolio tests passed
together in 358.06 s. After binding the review query parameters, the
document test passed again in 302.41 s. Formatting and Clippy passed.

```sh
cargo test --locked --offline -j2 -p fastgentic-compiler --test records_catalog portfolio:: -- --ignored --nocapture
cargo test --locked --offline -j2 -p fastgentic-compiler --test records_catalog portfolio::scoped_document_history -- --ignored --nocapture
```

The old read-only document lookup returned revision one for the buyer
and two for the seller. The test compared the byte lengths and digests
against the actual original and reviewed PMD files. Six private references
from three synthetic sources retained their digest, size, media type,
document, case, edition and review status. The oldest source supplied no
review. Later sources retained the reviewed first version and pending
second version. After reopening, same-request replay succeeded, altered
digests failed, and neither participant could read the other's references.
Target contents after replay and all three input files matched the
original checks. Live document publication, grants and signatures still
use the existing paths. This test does not confer authority to act.

### H10 · Pending review transfer through a signed records transaction

The same P3 provider passed the following test in 147.34 s. Formatting
and compiler test Clippy passed.

```sh
cargo test --locked --offline -j2 -p fastgentic-compiler --test records_catalog portfolio::review_transfer -- --ignored --nocapture
```

In a separate synthetic store, the seller's pending second PMD edition
was reopened after import. With only the applicable plan granted, a
different actor and six changed inputs failed without changing the
logical database or outbox. Concurrent requests for the same revision
had one winner. Reopening and replaying the winning request returned
success, the loser failed, and the finalized review had one matching
audit change. The buyer could not read it. The historical sources remained
unchanged and the original review stayed pending. The test covers an
isolated owner-scoped transition. It does not replace the live SQL
assignment, grant revocation or newest-document check.

### H10 · Shared assignment and supersession

With the same signed SQLite guest, the following test passed in 104.91 s
after correcting the expected error on cross-actor replay. Clippy and
formatting passed.

```sh
cargo test --locked --offline -j2 -p fastgentic-compiler --test records_catalog portfolio::revoke_review -- --ignored --nocapture
```

Two synthetic assignments use the original and revised PMD digests.
Withdrawing case membership denied reading and acting. A read grant
could not authorize a decision and a decision grant could not publish.
The publisher advanced to edition two. After restart the old document
failed even with the new row revision. The current assignee completed once.
A revoked caller could not replay that result. A different caller with
the exact grant received Conflict rather than the initially expected
Denied because the request ID was already bound to the first actor.
Only the original authorized replay succeeded. The logical database and
audit stayed unchanged across rejected operations and replay. Grants here
are supplied at the kernel boundary, so this does not exercise changes
to online gateway enrollment or refresh a live session.

### H11 synthetic exchange with two guarded writes

```sh
node examples/house-buying/portfolio/settlement-check.mjs
cargo test --locked --offline -j2 -p fastgentic-compiler --test records_catalog portfolio::settlement -- --ignored --nocapture
```

The existing SQL control passed all four decisions. The records probe
passed in 97.74 s with the signed SQLite guest
`cec456455924b006a9b055799f29c38ee0ad797af3b367428ecbec3c93727ec7`.
An initial audit query used the wrong namespace length. After correction
the independent reader saw one ordered receipt finalizing the mandate
and figures together. Changing the matter, edition, event, approval
digest, price digest or expected revision left the full logical dump
unchanged. The changed price exercises the second guard. Reopening the
provider and replaying returned success without a second receipt.
A fresh request at revision two failed. Formatting and targeted Clippy passed.

The synthetic issuer supplies both digests. This checks atomic consumption
of pre-authorized inputs for one exchange. It does not authenticate real
signatures, execute a payment or replace live settlement readiness checks.

### H12 pending proposal recovery · 30 December 2026

```sh
cargo test --locked --offline -j2 -p fastgentic-compiler --test records_catalog portfolio::proposal -- --ignored --nocapture
```

Passed in 146.18 s with the same signed SQLite guest as H11. Formatting
and targeted Clippy passed. The historical coordinator created a synthetic
sale, two instructions and a £615,000 proposal against £625,000. Executing
supersession and acceptance inside a rolled-back transaction produced the
reference projection. The importer read the pending state read-only.

After reopening, import replay succeeded. Substitution of either instruction,
a different case, a skipped edition, the previous price and a stale write
precondition each failed without a logical database change. On acceptance
and a second restart, replay left one current projection matching the legacy
result including both instruction digests. Another actor could not read it.
The original synthetic file remained byte-identical.

This verifies the current deal projection only. The test supplies a scoped
synthetic owner. Live coordinator routing, independent consent validation
and migration of the complete historical event stream remain separate.

### H13 historical coordinator recovery · 30 December 2026

Node 24.18.0 passed `node scripts/check-migration-inventory.mjs` including
`node scripts/check-coordinator-recovery.mjs`. The first attempt to add
coverage inside the existing retirement suite correctly invalidated its
review digest. The reviewed suite was restored unchanged. The inventory
now runs this additional independent synthetic test.

Two overlapping availability windows rejected days 12 and 19 and accepted
day 16. A backup carried two distinct payment holds. A wrong case and
revision could not verify a hold. Rolling back verification restored both.
A committed verification left one hold. Withdrawal survived restart,
prevented verification of the other hold and locked new proposals. The
original file remained unchanged. These are historical SQLite controls,
without gateway identity checks or a live records cutover.

### Fresh installed enrollment · 30 December 2026

Both public builders now take participant, settlement and clearance
rows directly from `sdk/tests/fixtures/house-review/enrolment.json`.
Only the frozen compatibility path still executes the historical plan.
The native factory inserts the rows during fresh private startup.
No resume hook or conversion of an existing installation was added.

Node 24.18.0 passed `node --test sdk/tests/house-enrolment.test.mjs`
and `node scripts/check-migration-inventory.mjs`. All five initial row
batches matched the prior local 0.5.6 packages in each mode. The in-memory
control confirmed parity with the historical SQL, a pending offer and
no signatures, deliveries, clearance decisions or completion events.

Using the installed 0.5.6 CLI and the H18 setup, rebuild both packages
with `node scripts/demos/webchat.mjs "$build" "$app" "$cli" "$descriptor"`
and run `prepare_built_portable_package --ignored --nocapture` with
FASTGENTIC_COMPLETE_SALE=1 and FASTGENTIC_TEST_INTERACTIVE=1 for assisted.
Both verified the reopened execution, effect, event, outbox and timer snapshots.

| Local sale | WASM SHA-256 | Executions | Receipts | Seconds |
| --- | --- | ---: | ---: | ---: |
| Manual | 614924615dfda05130bc1dcf44105cc802dcee4c95673f7e327711463f008b8d | 521 | 594 | 171.45 |
| Assisted | e38db4e92bb36b84813c5d0a66316da012a25f42abf82c4ed3d3dd8ab1fd82eb | 266 | 343 | 147.24 |

The sale data is synthetic. SQL-backed task handling and historical
ownership conversion remain outside this enrollment change.

### Retained SQL-built sale beside JSON enrollment · 30 December 2026

Repeat the H19 manual price confirmation procedure with the prior local
0.5.6 package built using the SQL plan as FASTGENTIC_PACKAGE. Generate
the next package with the JSON builder at da226c2c. The old and new
WASM digests were the H19 pair. Run once normally and once with
FASTGENTIC_TEST_DECLINE=1. The installed upgrade and pinned rollback
test passed in 75.75 s and 81.50 s respectively. The read-only observer
compared all participant, settlement and clearance rows against the JSON
at start and resume of each version. Four decisions per version retained
their original pins. Each sale produced exactly one corresponding outcome.
The old installation kept its database throughout. This is coexistence
and rollback evidence for the new initializer, not an in-place schema rewrite.

### H18 business database export and reimport · 30 December 2026

Set FASTGENTIC_TEST_SALE_REIMPORT=1 in the H19 manual and assisted
environments. Run the following separately on macOS with sqlite3
supporting .dump --preserve-rowids --nosys and the installed 0.5.6 CLI.

```sh
cargo test --locked --offline -j2 -p fastgentic --bin fastgentic concurrent_portable_upgrade_and_pinned_rollback -- --ignored --nocapture
```

Both versions of each synthetic installation stopped all their owned
services with pending work. The first manual rehearsal failed in staging
because SQLite generated sequence rows while importing, before explicit
sequence insertion. The corrected importer handles sequence counters
separately and compares their IDs and high-water marks. For each of the
four stopped sales it checked the full logical dump including row IDs,
integrity, foreign keys and the original file hash. It switched to a new
database inode, rolled back before accepting writes, then installed the
verified replacement. Recovery copies remain private to the test until
the temporary installation is discarded.

Manual passed in 74.16 s with four execution pins per version at start
and resume, both original histories and one accepted outcome per sale.
Assisted passed in 161.44 s with four pins per version at start and six
at resume. Both verified the original worker bindings and that services
made no human decisions. Formatting and Clippy with warnings denied
passed for the CLI and tests.

This Unix-only test accepts no external database path. Only the existing
synthetic business database was logically rebuilt. The journal, artifacts,
credentials, grants and deployment bindings stayed in place. No live
customer cutover, cross-owner remapping, records-schema conversion or
online concurrent writer support is claimed.

### Schema-only sale seeds · 30 December 2026

Both public packages now use typed native factory batches for all synthetic
rows, including portfolio cases, assignments, document assets, grants,
the pending proposal and signature dispatch. The schema-only seed stays
empty until private startup. The retained historical harness still prepares
a disposable copy. Its offer gate check passed stale price, tenant denial,
revocation, replay, dual consent and hold. The shared coordinator schema is
now an explicit delivery input for both sales.

Using Node 24.18.0 and the 0.5.6 H18 installed CLI procedure above,
compare each old and new seed in separate disposable copies. Enable
foreign keys, disable trusted schema, apply each recipe's initial_rows in
order with a common expiry, then compare every table ordered by rowid
including sqlite_sequence. All 33 tables matched with 254 manual and
258 assisted rows. Both application WASMs and app.js matched byte-for-byte.

| Installed run | Factory SHA-256 | Executions | Receipts | Seconds |
| --- | --- | ---: | ---: | ---: |
| Manual | 0e5087f9b40d22fdd3c7ce85a626df2ac3362ff4d3af5924ca99dee138b6d0cd | 520 | 593 | 360.53 |
| Assisted | d64272ecd892e9d6edc8a8f88f32ada5eb8e15d02fd268cea1ce5a61164eece3 | 266 | 343 | 251.49 |

Both complete-sale runs reopened successfully. Relative to the preceding
JSON enrollment runs, manual had one fewer document_asset read and receipt.
All other route counts matched. Timings include overlapping local tests.
The H19 manual upgrade with FASTGENTIC_TEST_SALE_REIMPORT=1 passed in
177.28 s. The observer verified the original DOCX and PMD hashes,
assignment deadlines, dispatch tasks and four pending pins per version.

Twenty Node tests and fourteen inventory tests passed. The inventory
Clippy, formatting and migration checks also passed.

```sh
node --test sdk/tests/house-enrolment.test.mjs sdk/tests/house-legacy-launch.test.mjs scripts/orchestration/demo-inputs.test.mjs scripts/orchestration/retirements.test.mjs
node scripts/check-migration-inventory.mjs --statement-callers
cargo test --locked --offline -j2 --manifest-path scripts/inventory/Cargo.toml --bin ci-impact --test change_impact
```

This changes initial enrollment only. The historical recovery harness
and 112 granted SQL statements remain. Real customer ownership and
operator migration were not exercised.

### Portfolio and exchange retirements · 30 December 2026

The [portfolio review](../cleanup/portfolio-retirement.md) covers three
superseded readers. The [exchange review](../cleanup/exchange-retirement.md)
covers the portal override. Seven of 140 historical SQL files have now
been retired, including three earlier settlement aliases. There are 133
remaining files including 112 granted statements. Existing installations
retain their original commands and schemas. No live data was migrated.

Node 24.18.0 passed the 20 enrollment, launcher, demo input and retirement
tests above. The house migration suite passed all 256 exchange cases and
three 28-matter recovery cases. Coordinator recovery also passed. The
signed portfolio suite passed seven tests in 273.90 seconds.

```sh
node scripts/check-house-migration.mjs
node scripts/check-coordinator-recovery.mjs
node scripts/check-migration-inventory.mjs --house-dispositions --statement-callers
cargo test --locked --offline -j2 -p fastgentic-compiler --test records_catalog portfolio:: -- --ignored --nocapture
```

The installed 0.5.6 rehearsal with synthetic assignments matched the
previous application WASM and webchat bytes and all row IDs in 33 tables
(254 manual rows and 258 assisted). The first build used an incorrect
registry directory. After correcting the harness, the first manual sale
timed out waiting for a DOCX delivery receipt. A fresh synthetic sale
passed the unchanged check. The timeout cause remains unconfirmed.
Both runs verified reopened snapshots, receiver restart and offline cache.

| Sale | Completed executions | Effect receipts | Seconds |
| --- | ---: | ---: | ---: |
| Manual retry | 520 | 593 | 316.78 |
| Assisted | 266 | 343 | 216.50 |

### H4 · Installed worker revocation and restart

Node 24.18.0 and the retained 0.5.6 runtime exercised a disposable local
assisted package with the enrolled Gemma model. The normal demo does not
give the estate agent directory administration rights. The test stages
one additional change grant in a new factory input before test signing.
It binds the synthetic controller, tenant, buyer worker and property.
An earlier input with noncanonical grant field order was rejected with
HTTP 422. The corrected pin uses the provider's sorted field order.

Use the installed H4 environment above. Start with FASTGENTIC_PACKAGE
pointing to the unmodified assisted factory output and BIN056 pointing
to the fastgentic test executable. Keep the source and copy separate.

```sh
fixture="$(mktemp -d)"
node sdk/tests/service-revocation-fixture.mjs "$FASTGENTIC_PACKAGE" "$fixture/app"
FASTGENTIC_TEST_REVOKE=1 FASTGENTIC_PACKAGE="$fixture/app" "$BIN056" installed_service_pickup_without_browser --ignored --nocapture
FASTGENTIC_TEST_REVOKE=0 "$BIN056" installed_service_pickup_without_browser --ignored --nocapture
```

The installed revocation case passed in 152.97 seconds. The controller
could not revoke the seller with the buyer grant. Both clearances remained.
Revoking the buyer then succeeded. The buyer submission stayed unprocessed
across gateway restart. The seller submission produced exactly one new
finding. The four prior execution and finding fingerprints survived.
The ordinary pause and resume control passed in 159.98 seconds with six
findings. Both cases preserved the human decision rows and matched local,
loopback and offline packages. Neither used a conveyancer login or browser.
This covers enrolled document intake within one synthetic installation.
The five-party interactive journey still coordinates browser sessions.

### H6 · Independent delivery observation

The signing harness checks automatic dispatch enrolment and absence of
an existing receipt before confirming once. It then observes the sender's
database for at most 45 seconds without sending another request. A missing
receipt reports whether the pair is still eligible and whether the independent
receiver has an inbox entry. Presence alone does not establish authenticity.
The observer still requires a verified signature, task, recipient, original
proofs and matching receipt digest.

On Node 24.18.0 both new tests in
`node --test sdk/tests/house-auto-delivery.test.mjs` passed. The combined
enrollment, launch, input, delivery and retirement suite passed 22 tests.
The migration inventory still reports 133 active SQL files and 112 grants.

An initial manual rehearsal incorrectly inherited assisted model settings
and failed installation with an unknown deployment key. With those settings
unset the installed manual 0.5.6 rehearsal passed in 235.88 seconds using
`prepare_built_portable_package --ignored --nocapture` and
`FASTGENTIC_COMPLETE_SALE=1`. DOCX and PMD receipts, registration, reopened
snapshots, receiver restart and offline cache matched. Route totals differed
from the earlier 520/593 run only in document_asset, with two reads instead
of one. The new totals were 521 completed executions and 594 effects.
The earlier timeout did not recur. Its original cause remains unknown.

### H22–H23 · Owner review of working screens · 30 December 2026

The owner accepted the displayed 40 home pages and 61 sale captures.
The [manual homes](pc17/homes/manual.json), [assisted homes](pc17/homes/assisted.json)
and [sale steps](pc17/homes/sale-steps.json) record exact image hashes.
Acceptance covers only those images. It does not cover other visual
states or the operational reliability of the underlying delivery.

Run each installed rehearsal with FASTGENTIC_TEST_HOME_GALLERY pointing
to the same empty private directory. The opt-in Playwright observer visits
the authenticated case overview of each of five participants before
their first action. It captures 1440 × 990 and 390 × 844 viewports in both
themes. All 40 full pages reported zero horizontal overflow and zero
axe-core 4.10.3 violations under the WCAG 2.0 and 2.1 A and AA checks.
Automated checks do not prove full accessibility.

The manual capture run reached registration and passed in 260.16 seconds.
The assisted capture run stopped after step 16 of 25 before authorising
exchange. Its 20 home pages were captured before that failure. The 18
assisted sale images in the separate sale gallery came from the earlier
successful sale. The other 43 sale images came from the 235.88-second
manual rehearsal.

### H6 · Receiver handoff at the listening deadline

The supervised adapter checked its three-second idle deadline before
accepting connections queued during its final sleep. The receiver now
checks that backlog before expiry. A single transaction still ends the
listen window. A loopback sender waits at most four times (25, 50, 100
and 200 ms) on connection refusal before sending any bytes. It never
repeats a write, reset, timeout or ambiguous acknowledgement. The two
earlier failures lacked transport traces. This change addresses a proven
race without attributing either historical failure to it.

```sh
cargo test --locked --offline -p fastgentic-local-infrastructure --test accept_window --test peer_proof --test mcp_arguments
cargo test --locked --offline --manifest-path components/providers/attestation/Cargo.toml
```

All six infrastructure tests and three attestation tests passed. Native
Clippy with warnings denied passed for the new accept window test and
the attestation tests. The external SDK lacked startup objects. For the
local rehearsal the 2026-12-05 nightly toolchain built both release guests
with its own wasm32-wasip3 standard library and wasm-component-ld. The
temporary linker adapter stripped the clang forwarding prefix from
export arguments only. Local features were protocol-adapters, invoice-ai
and workforce. No release artefact or installed library was overwritten.

| Local component | SHA-256 |
| --- | --- |
| Receiver | 0c1135750318121b2ebe138d3e7ec3c8f476728cd4023ec2c37e470d44fde228 |
| Attestation | dee4272ca7079f3d4a8ddeac395fe04c52ec6b5173a011a8cd894d754fe35da1 |

Fresh local test packages with these guests ran through the installed
0.5.6 rehearsal on macOS arm64. Both passed independent DOCX and PMD
receipt checks, registration, restart, local publication and offline cache
comparison. The assisted buyer and seller made the interactive choices.
These timings describe the test runs only.

| Mode | Executions | Effect receipts | Seconds |
| --- | ---: | ---: | ---: |
| Manual | 521 | 594 | 222.56 |
| Assisted | 266 | 343 | 195.70 |

### H8–H17 · Package contents and initial sale records

The [140-file inventory](pc17/package-sql.tsv) separates SQL included in
a fresh sale from the other grants and historical paths. Run the audit on
fresh package directories before starting a session.

```sh
node sdk/tests/house-package-audit.mjs "$MANUAL_PACKAGE" "$ASSISTED_PACKAGE" > "$SCRATCH/package-sql.tsv"
diff -u docs/evidence/pc17/package-sql.tsv "$SCRATCH/package-sql.tsv"
node --test sdk/tests/house-enrolment.test.mjs
```

Both packages use 14 ordered schema files and 32 identical named statements.
Assisted also grants document_publication_open. The remaining 86 retained
files are outside both package sets. That fact does not establish that
their historical callers can be deleted. Seven original files are retired.
The empty seeds matched the expected SQLite schema. Both modes shipped
app.js digest bc4580585c632012571a395b354bc1c77a4dd081d7ab0273464416f74a193056.
The shell and common JSON bindings matched. Assisted adds the simulation
and authorised work queues to the embedded JSON.

The isolated portfolio test installer now uses the same enrolment rows as
the public template. The historical SQL plan remains an independent test
reference. Before and after, all 254 rows across 33 tables and their IDs
matched after normalising the new session expiration. Both stores passed
foreign key checks. The older basic fixture refused the available PMD
validator digest and was not qualified. Its pin was preserved. Rebuilding
both public packages gave byte-identical file trees to the rehearsals above.

### H20–H21 · Protocol recovery and route comparison

The [per-operation totals](pc17/operation-counts.tsv) reconcile the two
installed runs with the updated transport. Each completed one exchange,
one release of keys and one registration. Both recorded two client
consents, two signatures, two countersignatures and two review decisions.
These checks use synthetic funds and signing identities.

Manual made 279 additional reads across clearance tasks, case details,
individual and listed documents, assets, workspace entry, case listings,
revision opens and signing tasks. Assisted added 24 executions for intake,
findings, participant instructions and replies, publication and submission.
Those routes produced 24 additional effects. The two assisted reviews
produced four more effects combined. That accounts for the observed
differences of 255 executions and 251 effects. The historical 208/275
observation lacks equivalent trace detail for a route-level comparison.

The separate local catalogue exercise used the 0.5.6 host, compiler,
CLI and tools with the updated protocol adapter and history-enabled SQLite
provider. The build required P3_DEV_ROOT pointing at the installed tools
and the locked federation client dependencies. After resolving those
inputs, independent A2A and MCP clients recovered a signed handoff,
observed scoped cancellation and read a common completion after a signed
SDK action.

```sh
node scripts/pr14/hosted/signed-catalogue.mjs --build "$WORK/app" "$FASTGENTIC_COMPILER" "$LIB/registry" "$GUESTS"
node examples/federation/signed-handoff-task-check.mjs "$WORK/app/application.wasm" "$GUESTS/local.wasm" "$GUESTS/sqlite.wasm"
```

The second application was the service desk. This demonstrates transport
reuse and durable task control. Independent firm operations remain subject
to the [PC-20 exercise](../../prs/PRs/PC-20-cutover.md#house-buying-customer-and-operator-verification).

### Native engine qualification · 30 December 2026

[Run 52804443734](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/52804443734)
on qualification/pc17-engines at ba75f498 built source
3647af92288b4f5c1333623d319d055eda54a326d2ddff7312f0a154abff0ea3.
All six jobs passed. Independent review verified six archive digests
and twelve extracted compiler and host hashes against the proposed
[inventory](../../scripts/binstall/engine-pins.json). Four binary hashes
changed. The distribution engine-run and check-sources checks passed.

- `cargo test --offline --locked -j2 -p fastgentic-distribution` passed
  62 tests. Thirteen environment-dependent tests were ignored.
- The standalone check-published-source test suite passed all three tests.
- `npm --prefix sdk test` initially failed four launcher assertions because
  the child process inherited the SDK working directory. Resolving the
  repository root from the test module fixed all four. All 102 tests
  passed, including a separate rerun of the four from the repository root.

This run qualifies the native engine pairs only. No release was published.

### H7 · Executed passages in the installed assisted sale

On 30 December the macOS arm64 rehearsal used the local 0.5.6 CLI,
Node 24.18.0, Gemma 3 and the assisted factory output from the receiver
test above. Run the installed sale rehearsal with
FASTGENTIC_COMPLETE_SALE=1 and FASTGENTIC_TEST_INTERACTIVE=1.

Each private receipt must identify a different completed execution in
the local tenant. The audit checks its runner, route, contract and exact
input. It hashes the corresponding file from publications or incoming,
then compares the entire quoted passage with the PMD body. This includes
the buyer's private contribution and seller's fixtures submissions.
The two firms shared the second revision of the memorandum. The other
four findings were private. This tests exact passages in the fixed sale.
It does not prove retrieval from previously unseen documents.

All six matched. Registration, gateway restart and offline cache checks
passed in 147.97 seconds with 266 completed executions and 343 receipted
effects. A separate read-only probe during restart failed to open the
SQLite journal for an integrity check. The normal audit subsequently
completed integrity, backup and reopen checks on the same session.

Run `node --test sdk/tests/house-auto-delivery.test.mjs` for altered
amount, truncation, wrong revision, changed bytes, reader, submitter,
case and receipt mismatches. These are negative tests of the audit.
The SDK suite passed 104 tests and the orchestration subset passed 20.

### H18 · Historical package inputs

The [installation inventory](pc17/history.tsv) records four distinct
publisher-signed local snapshots. The installed CLI verified every
artifact and reported ready for all four. The original cache stayed
unchanged. Use the installation digest in column four for each check.

```sh
fastgentic --json demo doctor "$demo" --version "$installation"
```

The upgrade test stages a disposable copy under test publication keys.
It uses the archived descriptor bytes and files from the same installation.
The replacement descriptor can differ across releases. The test requires
the same demo and application path and binds each descriptor hash to its
own test publication. No production verification logic changed.

```sh
export FASTGENTIC_PACKAGE="$tree/files"
export FASTGENTIC_DESCRIPTOR="$scratch/prior.json"
node -e 'process.stdout.write(require(process.argv[1]).manifest_bytes)' "$tree/installation.json" > "$FASTGENTIC_DESCRIPTOR"
export FASTGENTIC_NEXT_DESCRIPTOR="$PWD/examples/$demo/demo.json"
export FASTGENTIC_NEXT_PACKAGE="$candidate/app"
export FASTGENTIC_TEST_SALE_REIMPORT=1
export FASTGENTIC_RETAINED_RUNTIME="$(command -v fastgentic)"
cargo test --offline --locked -p fastgentic --bin fastgentic concurrent_portable_upgrade_and_pinned_rollback -- --ignored --nocapture
```

Supply the model cache and settings from the assisted rehearsal for
assisted inputs. Keep the test executable fixed during each run.
Rebuilding it during the initial 0.5.9 rehearsal caused the CLI identity
check to fail. The initial 0.5.6 and 0.5.8 attempts correctly rejected
the old launch descriptor against the replacement application.

Manual 0.5.4 passed in 85.23 seconds. Each installation retained four
pending decisions through stopped database reimport. The original
session resumed after upgrade and the new session after rollback.
Both preserved their execution pins. Unassigned, concurrent losing and
stale approvals were rejected.

With the versioned descriptor harness at ec040162, all three assisted
rehearsals passed on macOS arm64 with local Gemma 3.

| Publisher version | Seconds | Prior worker executions | Replacement worker executions |
| --- | ---: | ---: | ---: |
| 0.5.6 | 157.13 | 4 → 6 | 4 → 6 |
| 0.5.8 | 162.77 | 4 → 6 | 4 → 6 |
| 0.5.9 | 147.30 | 4 → 6 | 4 → 6 |

Each pair preserved four original execution IDs and pinned digests
through database reimport, with two findings per firm. The old session
resumed after concurrent preparation and the new one after explicit
rollback. Each handled one additional submission per firm. No service
made a human decision. The test checked the signed worker source against
the session composition, rejected a stale publication and preserved the
sequence high-water mark.

These are the signed snapshots identified by installation digest in the
inventory. The assisted 0.5.6 snapshot differs from the 27 December
development rehearsal. The historical webchat hashes also differ. The
separate H19 price confirmation exercise proves a compatible JSON change
with the same host and webchat. The current manual and assisted webchat
hash is bc4580585c632012571a395b354bc1c77a4dd081d7ab0273464416f74a193056.

The CLI suite passed 92 tests with six ignored by default. The
`fastgentic-events` scoped_flows suite passed 11 including altered gift
amounts. Targeted CLI Clippy with warnings denied, Rust formatting,
the house migration checks, both inventory checks and distribution
check-sources passed. The inventory still contains 112 granted SQL
statements and 21 other retained SQL files. These tests cover recovery
of the existing installations. They do not establish parity for replacing
those paths with shared record plans.

### H7 · Runtime passage retrieval on 31 December 2026

The activated service can append a single policy-selected UTF-8 byte range
to an existing string input. The signed job pins the input field, offset,
length, passage SHA-256 and whole publication SHA-256. The gateway uses
the same verified bytes as the evidence check. Incoming submissions
require a matching receipt from the private reader first. No file grant
or lookup path reaches the worker. The input limit still applies after
JSON encoding. The original fixed inputs remain supported.

At commit 442b193f the disposable fixture selected
a unique occurrence of each of the six original passages, removed the
text from the corresponding start input and updated the directory and
activation grants for the resulting policies before test publication.
At that commit the public demo template remained compatible with the released CLI.
Run with the locally built candidate runtime and the H18 assisted
settings, model objects and descriptor.

```sh
node sdk/tests/house-passage-fixture.mjs "$candidate/app" "$scratch/app"
export FASTGENTIC_PACKAGE="$scratch/app"
export FASTGENTIC_RETAINED_RUNTIME="$candidate_runtime"
cargo test --offline --locked -p fastgentic --bin fastgentic installed_service_pickup_without_browser -- --ignored --nocapture
```

The local 0.5.6 development executable had SHA-256
d49c80c2cdeeea5fe64e746f39e42a6726e4ad4e6a36ea25d3cee5d4202a4b90.
The signed application source remained
e38db4e92bb36b84813c5d0a66316da012a25f42abf82c4ed3d3dd8ab1fd82eb.
On macOS arm64 the run passed in 242.74 seconds with Gemma 3. The
services produced two findings each without participant tabs. Pause
and restart preserved the executions. On resume, the submitted buyer
and seller evidence each produced one new finding. The audit matched
the recorded inputs with the source bytes and found no changes to human
decisions. Local, loopback and offline cache installations matched.

The CLI suite passed 93 tests with six opt-in tests skipped by default.
The SDK passed 104. Targeted Clippy and formatting passed. Negative
unit cases cover changed bytes, invalid bounds, an incomplete UTF-8
character, a non-string destination and encoded size limits. This test
does not exercise arbitrary new publications, human escalation on model
uncertainty or the full 25-step sale without browser coordination.

### H7 · Standard assisted factory · 1 January 2027

Commit 806a7739 replaces the separate passage converter with enrollment in
the standard assisted factory. The builder verifies each document digest
and requires a unique occurrence of the requested passage. The prompt
prefix and byte range are bound before the activation and directory
grants are calculated. The recipe declares the new requirement and
qualification rejects older runtimes. Previous signed packages retain
their existing inputs.

The standard webchat builder used the local provider set and the
installed compiler tools. The isolated harness used the locally built
0.5.7 development CLI and disposable signing keys on macOS arm64. It
verified 2,030 files, all five participants, the four human instructions,
six executed passages, both signatures and transport receipts, simulated
registration, restart, and offline cache preparation. Gemma 3 ran locally.
The run took 539.73 seconds including preparation and restart. It recorded
266 completed executions and 343 effects with receipts. The earlier
attempt selected the CLI executable instead of its test harness and
exited at argument parsing. No published installation was changed.

| Artifact | SHA-256 |
| --- | --- |
| Local CLI | 18f64a2fba88df7418f495b7735586314222402e71ad5e5c10993677c17181fc |
| Application | e38db4e92bb36b84813c5d0a66316da012a25f42abf82c4ed3d3dd8ab1fd82eb |
| Shared webchat | bc4580585c632012571a395b354bc1c77a4dd081d7ab0273464416f74a193056 |

Use the installed sale environment above with the candidate CLI, the
standard assisted descriptor and the matching local tools and providers.

```sh
node scripts/demos/webchat.mjs "$scratch/build" "$scratch/app" "$FASTGENTIC_RETAINED_RUNTIME" examples/house-buying-assisted/demo.json
export FASTGENTIC_PACKAGE="$scratch/app"
export FASTGENTIC_COMPLETE_SALE=1 FASTGENTIC_TEST_INTERACTIVE=1 FASTGENTIC_LOCAL_BROWSER=1
cargo test --offline --locked -p fastgentic --bin fastgentic prepare_built_portable_package -- --ignored --nocapture
```

The CLI suite passed 93 tests with six ignored by default. Distribution
passed 62 with thirteen ignored. SDK passed 105 and the focused Node suite
passed 31. Targeted Clippy with warnings denied and documentation checks
passed. Independent review found no code blockers. Distribution
check-sources rejected the Cargo manifest and lockfile version change.
The six platform builds must be qualified before packaging a release.
The owner requested no pushes during local completion.

The signed application and webchat hashes are unchanged. The browser
still orders the synthetic client steps. The package SQL inventory is
unchanged. These results establish exact retrieval for enrolled documents
and do not establish handling of unseen conflicting submissions.

### H4 and H7 · Reconcile the restarted sale · 1 January 2027

Rebuilt the standard assisted package at d0a85ace with the H7 procedure
above. The application WASM digest remained
`e38db4e92bb36b84813c5d0a66316da012a25f42abf82c4ed3d3dd8ab1fd82eb`.
The webchat changed. It now requires every declared finding and rejects
unexpected fields, empty contracts and conflicting answers. The fixture
checks the expected keys against both firms' application outputs.

The 0.5.7 local installed test ran for 324.30 seconds and passed. The
five participants completed the sale with four client instructions,
three completed intake jobs per firm, six matching private findings,
266 completed executions and 343 effect receipts. Local, loopback and
offline cached packages matched. The test observer at 2389903d checks
the complete intake journal against the receipts after restart. A separate
SQLite fixture rejected an extra execution, duplicate receipt, wrong
tenant, incorrect worker and failed execution. All 107 SDK tests passed
with Node 24.18.0, as did `node scripts/check-migration-inventory.mjs`.
Independent review found no blockers in either change.

The negative response cases are SDK fixtures. This evidence does not
establish a durable human handoff for an unseen submission or retirement
of browser sequencing and historical SQL. No public delivery was run.

### H7 · Assigned review after contradictory inference

Local assisted 0.5.10, debug CLI 0.5.7 and the installed Gemma model ran
the H7 procedure with application SHA-256
`c0e8300206004ca90ef529bd16f897df47067b4f0b572ac13835526c1762efff`.
The regular interactive run passed in 348.14 seconds with four client
instructions, 266 completed executions and 343 receipts. All 108 SDK tests
passed. Fixture tests cover six field mappings across the two firms and
stable request keys on retry. The existing review flow checks the current
document assignment and revision. No new permission or action was added.

For the negative test, retain the H7 environment and installed test harness
in BIN057. Use only disposable signing material and a fresh package copy.

```sh
fixture="$(mktemp -d)"
node sdk/tests/house-conflict.mjs "$FASTGENTIC_PACKAGE" "$fixture/app"
FASTGENTIC_PACKAGE="$fixture/app" FASTGENTIC_COMPLETE_SALE=0 FASTGENTIC_TEST_CONFLICT=1 "$BIN057" prepare_built_portable_package --ignored --nocapture
```

The first fixture changed a question without updating the policy and was
rejected during activation. The corrected test binds the new question to
the worker policy, directory and instruction grants before test signing.
Profile SHA-256 was
`93c1a1f1f15aadc05de353f02914cda20609d83bdea6dc24caff9605643193a2`.
The installed test passed in 340.50 seconds. Five tabs opened, the buyer
firm received exactly one pending inspect_uncertain review for lender
revision 1, and the same journal row survived a gateway restart unchanged.
The review stayed unanswered and no completion event occurred. Local,
loopback and offline packages matched. This uses a contrary question on
the enrolled document. It does not exercise independent operator input,
unseen submissions or browser-independent orchestration.

### H12–H14 · Exact record receipts in historical compatibility sessions

Independent review at 5f5d901b cleared the [five receipt retirements](../cleanup/coordinator-receipts.md).
The new plans produce the same bytes for case creation, reconciliation,
date, fraud report and payee verification as the original ledger. The
installer creates them exclusively in a new synthetic session. Existing
signed installations retain their original files and grants.

On Node 24.18.0, `node scripts/check-migration-inventory.mjs` passed
including both recovery suites. `cd sdk && npm test` passed 110 tests.
The original manual comparison package failed frontend equality because
it predated the handoff change. Rebuilding it with the same SDK and rerunning
`node sdk/tests/house-package-audit.mjs "$MANUAL_PACKAGE" "$ASSISTED_PACKAGE"`
confirmed the same installed statement sets. The [inventory](pc17/package-sql.tsv)
now has 12 retired sources, 47 used by at least one installed package and
81 outside both packages. Of the 128 retained sources, 107 have local SQL grants.

For an isolated compile check, initialized a clean project with the local
0.5.7 CLI and copied the coordinator application and records into it. Used
the retained registry with permissions collected by capability kind from
those two definitions, as in the compatibility installer. Validation and
build passed. Inspection verified the signed coordinator component
`fcd651dc1521761681335be43b1fd8cac44aad38993f24678c3cdfb07ca0d14e`.
The readback and rollback tests exercise SQLite directly. The old PR-15
deployment registry was unavailable here, so the historical full federation
launcher was not rerun. Browser sequencing remains in the assisted sale.

### H12–H14 · Signed coordinator follow-up

Ran the historical synthetic coordinator against the local CLI 0.5.7 and
its retained host and compiler. Used an isolated home, cache and assets
directory, a local qualification manifest with the two binary digests,
the release registry copied to pr-15/registry and its parallel extension
and runtime copied to pr-17/parallel-registry under the fixture names
parallel.extension.json and parallel.wasm. This checks the new runtime,
without claiming a reproduction of the original PR-15 binaries.

The original exported definition failed sandbox lowering when supplied
with compiler-derived metadata. At c43b2469 the compatibility installer
re-derives those fields using the pinned extensions. Both harnesses
required identical rebuilt WASM and produced the digest recorded above.
An initial lookup by filename failed because the capability included a
version. The installer now uses the registered extension ID directly.
The buyer service needed loopback access. Its sandboxed startup failed
before any consent. With socket access the old test expected Denied
but the host returned the redacted event delivery unavailable error.

- `node examples/house-buying/coordinator/check.mjs` passed with socket
  access. The buyer's wrong-role delivery returned an error and the same
  waiting seller execution at revision 11 was unchanged byte for byte.
  Two independently signed votes reached acceptance at revision 18.
- `node examples/house-buying/coordinator/settlement-check.mjs` passed.
  The signed host used all five generated receipt reads. Both payment
  holds required independent verification. Retrying the key release
  produced only one recorded event and registration completed.
- `node scripts/check-migration-inventory.mjs` passed with the new
  installer review pins and the consent test fingerprint.

This is a synthetic historical coordinator rehearsal. The installed
interactive demo still orders steps through the browser.

### Seller and coordinator receipts, 1 January 2027

At 92736727 the signed sellerfirm/check.mjs run completed nine enquiry
transitions and closed both evidence requests with tenant-scoped denial
checks (component d47118d83fc1f66f08b559ffc43ca19dbe5b127db468647a8ee495f9a7abacad).
Both coordinator/settlement-check.mjs modes passed with component
f3882e3ef4c9a6f75c13cf2ca20a7abc2f2cbf61bdeb8839d93a5992f7e38aca.
The exception path blocked completion. These runs used synthetic records
and the local 0.5.7 CLI. The SDK passed 112 tests. The migration inventory
passed with 30 retirements and 110 remaining SQL files.

### Shared settlement and clearance guards, 1 January 2027

Independent reviewer /root/review accepted six source retirements and the
prior house recovery decisions at 5624af62. The offline fixture derives
six provider statements from two JSON plans. It checks the ordered inputs
and binds the operation to its grant. Existing SQLite views and triggers
still decide eligibility. This change removes duplicate source statements
and preserves the original SQL at execution.

Node 24.18.0 passed scripts/check-migration-inventory.mjs including all
three recovery suites, 114 SDK tests and 13 demo input tests. The package
audit compared both fresh packages with the same webchat bundle and six
generated statements in each. The 140 historical files now comprise 36
retired, 41 used by one or both packages and 63 outside both. Of the 104
remaining, 83 are statements and 21 are schemas.

The two local packages share web/app.js SHA-256
`6bd71355cdfb96bbefb4599db3561a155c95e734f2427d54ee42314d3da73a3f`.
The manual SQL release JSON hashes to
`79965932128be52e87e3b2ae3f8d44f5f5edb6e927d9f1fabc166f0fa3a13d2c`
and assisted to
`7363ec0da5ebad10a78dc3dc12f3ed4690bfe3a0e7236a83f1f015f983582832`.

The installed 0.5.7 prepare_built_portable_package harness passed the
interactive assisted sale with Gemma 3 in 458.34 seconds. All five tabs
opened. The reopened snapshot recorded 266 completed executions and
343 effect receipts. The audit matched each assigned decision once and
verified the local, loopback and offline package copies. This test still
uses browser sequencing and a synthetic publisher.

The full manual package passed in 457.92 seconds with 515 completed
executions and 588 effect receipts. Both document formats, exchange,
registration, exact decision counts, snapshot reopen and offline cache
passed. The initial setup rejected an assisted-only deployment setting.
The successful manual rehearsal omitted that setting. Two initial invokes
returned HTTP 401 for seller and buyer conveyancer. All five tabs reached
the case without intervention.

The [route comparison](pc17/guard-routes.tsv) reconciles both columns to
each log's execution and effect totals. Against the prior 520/593 manual
retry, document reads fell from 223 to 218. All other 21 manual routes and
all 32 assisted routes matched. These aggregate counts do not establish
why the number of document reads varied.

An isolated manual launch of the same package with FASTGENTIC_COMPLETE_SALE=0
verified all five automatic tabs without an HTTP 401. Entry returned HTTP
200. This single retry does not identify the cause of the earlier errors.

### Coordinator, seller and funding authority · 1 January 2027

The local 0.5.7 synthetic runtime exercised three signed profiles. The
following SHA-256 values identify the reproducible signed profile inputs.

| Profile | SHA-256 | Observation |
| --- | --- | --- |
| Coordinator | `ab3371b77905a96e26ebdbf3555305cd6c6c10c735bad740f2819a5abb4361e7` | Settlement and exception runs passed. Two independent holds, one key release on replay, registration, denied withdrawal and escalation blocking completion. |
| Seller | `c26c9a2de5fe745aeafb241e67915bbcb89e7f9c05df8798fe2984bb98df64f7` | Nine transitions closed both enquiries. Recovery retained all six revisions. |
| Buyer funding | `a1bd5c0466ac5825d3332a39bb611ab6a0c5b775d7494749b27aaa07eb244ff6` | A fresh buyerFirm session exercised clear_gift and clear_finding. Swapping the actor and route, incrementing the version or changing the recorded attestation failed. Repeating each original input returned the same receipt. |

Run coordinator/settlement-check.mjs with and without --exception and
sellerfirm/check.mjs under examples/house-buying with the qualification
assets. For the buyer probe use FG-CONV-001 revision 1, gifted_deposit
and missing_certificate. Read each current requirement as reviewer and
submit its version and digest with a synthetic 64-character hex attestation.
Use specialist for the gift and reviewer for the certificate.

At 3c700258 independent review cleared the 50 retirements after the
settlement fixture changed to the generated specialist operation. Node
24.18.0 passed npm test under sdk (119 tests) and
node scripts/check-migration-inventory.mjs. The latter exercises the
specialist write inside a rolled-back transaction. The full browser sale
was not repeated for this fixture change. Of 90 remaining SQL files,
69 are statements and 21 are schemas. The package audit still identifies
41 in the two local packages and 49 outside both. Existing signed sessions
retain their original statements.

## SQL source retirement

The [package inventory](pc17/package-sql.tsv) now accounts for all 140
house-buying SQL files. Of the final 90, ten JSON plans supply 70 operations
and 20 migrations. Both installed packages use 14 migrations and 26 operations
from this group. Assisted mode uses one further operation. The other 49
sources served separate profiles or compatibility checks.

At b6c8665b the independent reviewer approved refreshing the retirement
hashes. Two staging paths now verify the original permission and bind
the replacement permission to the final operation bytes. An ignored Rust
test exposed a remaining dynamic file lookup in the pending proposal
oracle. It now compiles the coordinator schema and six operations from the
same plan. Existing signed installations and live records remain untouched.
Generated SQLite, embedded setup and recovery queries, and historical
artifacts are outside the count of retired source files.

Local checks used Node 24.18.0 and Cargo 1.97.0. The SDK passed 122 tests
and the demo input suite passed 13. The three record plan tests also
passed against a git archive of d09eb6b0 using the
[direct comparison procedure](../cleanup/house-record-plans.md).
The migration inventory with --house-dispositions --statement-callers
reported 140 retired, zero active and zero remaining source statement
grants. The package audit reproduced the checked-in TSV byte for byte.

The local 0.5.7 CLI ran both synthetic five-participant sales in Chrome.
Manual produced 521 completed executions and 594 effect receipts.
Assisted produced 266 and 343 respectively in 601.19 seconds.
Both installed packages used the same web client. SHA-256 digests follow.

| Component | SHA-256 |
| --- | --- |
| CLI | `18f64a2fba88df7418f495b7735586314222402e71ad5e5c10993677c17181fc` |
| Shared app.js | `6bd71355cdfb96bbefb4599db3561a155c95e734f2427d54ee42314d3da73a3f` |
| Manual sql.json | `7c001237dbf67e07438f3218401e543c5dfb26db36aa32fa17c73dd6a6ad29a3` |
| Assisted sql.json | `da8e0542e3cc8355f790157dfdc23231fef0c1c365843f6d6192c3a332e71ef7` |

The manual run finished in 887.69 seconds. Both verified offline reuse.
The signed settlement check reached registration with two fraud holds
and one key release. The seller check closed both evidence requests in
nine enquiry transitions. Buyer funding verified clear_gift and clear_finding.

The ignored records_catalog portfolio tests using packaged P3 SQLite
passed six of seven in 1324.05 seconds before the oracle correction.
The failed migrate_pending_proposal case then passed separately in
340.11 seconds. The other six were not repeated. Cargo formatting,
Clippy for the compiler records_catalog target with warnings denied,
and scripts/check-native-boundary.py passed. These local checks do
not cover hosted release qualification or the parked performance gate.

## Installed client coordination and profile generation

The local manual 0.5.7 and assisted 0.5.12 packages use the same webchat.
The earlier H7 limitation on sequencing applies to previous releases.
In the new candidate the browser sends authenticated participation,
start, pause, resume and human choices. The installed rehearsal client
owns the cursor, resolves conditional paths, verifies live offers and
waits for receipts. In interactive mode every client instruction requires
the assigned person's choice. The estate agent starts the rehearsal once.
The two analysts still process evidence under their own workforce grants.
See [the trust boundary](../adr/0083-installed-rehearsals.md).

The publisher resolves the property by ID and binds the named parties,
evidence sources and private receipt reader from declarations. It derives
the receipt permission from the compiled read operation. Both modes
generate workspace routes from an explicit subset of application exports.
The independent review at f891f4b1 compared all 20 base, 21 manual and
27 assisted public routes and document permissions with the previous
profiles. No preconfigured session or user-supplied profile is required.
The factory still materializes private configuration, creates keys and
populates typed synthetic rows in a fresh schema. No new installed sale
uses the legacy portal, its relay scripts or its prepared worker.
Existing source-session recovery, Explorer and historical test oracles
remain separate. These results do not authorize migrating real records.

Independent review at 536e01e8 caught stale pause handling. The webchat
now refreshes authoritative progress without repeating the control and
disables controls on loss of contact. Review approved the correction at
4c93d166 and the revised profile inputs and 76 affected retirement pins
at f891f4b1. The house inventory reported 140 retired and zero active SQL
files. The package audit matched the prior TSV. No frontend design changed.

| Local candidate | SHA-256 |
| --- | --- |
| CLI 0.5.7 | `d12294fc143d25737d77bf2ef1b2c7083cd1a8219bb2765b9e3a30aae75bfbc9` |
| Shared app.js | `2a229c5d0eef78c7675ba52235dda609a49fc0bed21b1ff1bd58f80b48b8e9e5` |
| Manual profile template | `cbc3176c6ecbc092bf7c042f75f40754e9fa92f0ddcdc8b9ecccbd7452feda3b` |
| Assisted profile template | `9df728b67dd2a0d060b468220be2b00f8b000466aa4393c07f7c39d9bfce540f` |

Reproduce with the installed sale rehearsal environment above and the
freshly built CLI and test harness from the same checkout. Run each
case in a new disposable installation. Use the matching descriptor
and package for each mode and retain settings only for assisted mode.

```sh
cargo fmt --all -- --check
cargo test --locked --offline --bin fastgentic
cargo clippy --locked --offline --bin fastgentic --tests -- -D warnings
python3 scripts/check-native-boundary.py
npm test --prefix sdk
node --test scripts/orchestration/demo-inputs.test.mjs
node scripts/check-migration-inventory.mjs --house-dispositions --statement-callers
node sdk/tests/house-package-audit.mjs "$MANUAL_PACKAGE" "$ASSISTED_PACKAGE"
FASTGENTIC_COMPLETE_SALE=1 FASTGENTIC_TEST_INTERACTIVE=1 "$BIN057" prepare_built_portable_package --ignored --nocapture
FASTGENTIC_COMPLETE_SALE=1 FASTGENTIC_TEST_INTERACTIVE=0 FASTGENTIC_TEST_SIMULATION_PAUSE=1 "$BIN057" prepare_built_portable_package --ignored --nocapture
```

The CLI suite passed 97 tests with six ignored by default. The SDK passed
119 tests and demo inputs passed 13. Formatting, native boundaries, WIT
consistency and Clippy passed. Early runs exposed expired sessions during
a long status request and a missing empty-object default for a findings
read. Both were corrected. The initial manual cache comparison detected
a changed test executable after a local rebuild. The repeat used one
unchanged binary. The interactive run passed in 759.49 seconds with
266 completed executions and 343 effect receipts. The final generated
assisted package matched that run byte for byte. The browser issued
no review invocations, document uploads or presentation actions.
The independent journal check verified one execution per assigned
decision. The gateway rejected unauthorized controls, a stale revision,
forged progress and the revoked session.

The manual run passed in 701.37 seconds with 520 completed executions
and 593 effect receipts. Hands-free mode completed all 21 instructions
including a pause and resume in 585.82 seconds with 265 completed executions
and 352 effect receipts. Interactive mode includes additional human
instructions. The number of reads and effect receipts varies with task
availability. The role audit checked exact decisions independently of
those totals. All three final runs matched local installation, loopback
publication and offline cache.

One earlier interactive run and one hands-free run stopped after
countersigning when the evidence response task was unavailable. Waiting
now bounds repeated reads of the offer. It never repeats a signature or
delivery. The hands-free failure also occurred with the revised wait.
A new installation passed with the same package. The earlier failure
has no confirmed transport diagnosis. Treat this as an intermittent
delivery risk and inspect the receiver and signed journal before recovery.

The contrary finding test used the H7 disposable conflict fixture with
FASTGENTIC_TEST_CONFLICT=1 and FASTGENTIC_COMPLETE_SALE=0. It passed
in 689.71 seconds. The gateway stopped at the mismatch and the same
unanswered review survived restart. No client approval was replayed.
The timings above are end-to-end test durations. The performance gate,
real operator verification and hosted release checks are outside this run.

## Local acceptance of delivery and retained sales

2 January 2027, macOS arm64, Node 24.18.0, Rust 1.97.0, Chrome and
the installed 0.5.7 candidate. Implementation through `45038d5c`.
The tests use disposable sales, test signatures, synthetic organisations
and local publication. The protected GitHub workflow was not run.

### Countersigning

The previous flow treated an unconfirmed send or a failed receipt write
as completion. That allowed a client to advance to a task whose evidence
did not exist. The signed definition now requires both confirmation and
a committed receipt for enrolled dispatch. Explicit offline outbox mode
still stores signatures without sending. A refused connection can wait
up to 3.075 seconds across seven backoffs before the final attempt.
There is no resend after a write, reset, timeout or ambiguous response.
Reconcile the signed journal and receiver inbox before intervening on a
rejection. Never re-sign to recover an acknowledgment. The historical
failures lacked traces to identify which network operation failed.

The attestation provider built with the H6 nightly and linker adapter
has SHA-256 `75a3aba9700915d7a657d8087a3535fe06229275b402206cf77918334f36a24f`.
Three provider tests passed, including refusal through the seventh delay
and exhaustion. Six delivery tests passed, including the condition on
both receipt checks. Independent review of `9e27b569` approved refreshing
the eight affected retirement hashes. Both packages again accounted for
140 retirements. The inventory reported zero active PC-17 SQL files.

### Upgrade, claims and recovery

The first attempt correctly withheld signing before the revised offer
was accepted. The revised test opens four waits in each installation.
It accepts the offer through authorised decisions before opening the
signing actions. Reopening the two sessions after rollback uses a
separate read-only proof check that never submits an approval.

The installed upgrade test passed in 1195.01 seconds. All eight
executions retained their original application hash. Eight pairs of
concurrent submissions produced one winner each. The other participant,
the racing loser and stale actions were rejected. Only the revised
application required the extra price checklist confirmation, persisted
the checked choice in the workflow and subscribed to price_check.
Replay of that confirmation was rejected for both buyer and seller.
The host, web assets and service definitions remained unchanged.

| Artifact | SHA-256 |
| --- | --- |
| Original portfolio | `617877b7185078f5b07746305b3875bc188f11952975569dafe4df4095b2afa3` |
| Revised portfolio | `ee7d1747d1a20617c96eb5e37ce32c13774a2a55999820743894f20c68b0e999` |
| Shared app.js in both releases and assisted mode | `2a229c5d0eef78c7675ba52235dda609a49fc0bed21b1ff1bd58f80b48b8e9e5` |

Both sessions verified five participant homes and independent author
and peer signatures on the original and reviewed DOCX and PMD bytes.
The observer interrupted and reconnected eight journal subscriptions
during review. The independent verifier rejected substituted originals.
Each receiver acknowledgment bound the exact two proofs. Four stopped
database reimports covered pending and signed states. Each compared
logical exports, row IDs and sequence counters, restored the previous
database and repeated the cutover. Both installations reopened with
unchanged proof digests and verified receiver acknowledgments.
No external customer ownership was inferred.

Use the H6 provider build and the installed client build procedure above
with fresh package directories. Use absolute paths for the retained
runtime, Chrome, compiler library and package variables.

```sh
cargo test --locked --offline --manifest-path components/providers/attestation/Cargo.toml
node --test sdk/tests/house-auto-delivery.test.mjs
node scripts/check-migration-inventory.mjs --house-dispositions --statement-callers
node sdk/tests/house-package-audit.mjs "$MANUAL_PACKAGE" "$ASSISTED_PACKAGE"
node sdk/tests/house-upgrade-fixture.mjs "$scratch/upgrade"
export FASTGENTIC_NEXT_PACKAGE="$scratch/upgrade/app"
export FASTGENTIC_DESCRIPTOR="$PWD/examples/house-buying/demo.json"
export FASTGENTIC_PACKAGE="$MANUAL_PACKAGE" FASTGENTIC_LOCAL_BROWSER=1
export FASTGENTIC_TEST_SIGNED_UPGRADE=1 FASTGENTIC_TEST_PRICE_CHECK=1 FASTGENTIC_TEST_SALE_REIMPORT=1
cargo test --locked --offline --bin fastgentic concurrent_portable_upgrade_and_pinned_rollback -- --ignored --nocapture
```

### Migration and isolation

Ten SQLite and portfolio cases passed in 2337.85 seconds using the H8
provider. The filters selected the seven portfolio cases and three
SQLite cases. The other 18 cases, including PostgreSQL, were outside
this run. These covered conditional uniqueness, cross-principal grants,
revoked reviews, scoped historical pages and documents, pending proposals,
transfer, reservation history, migration recovery and single settlement.
The retirement suite also exercised coordinator holds, funding, stale
tasks, seller rollback and the audited settlement transitions.

```sh
cargo test --locked --offline -p fastgentic-compiler --test records_catalog -- --ignored --nocapture --test-threads=1 portfolio:: sqlite_migration_recovery case_membership_and_active_uniqueness sqlite_reservation_and_history --skip postgres
```

The recorded runs invoked the compiled Cargo test binaries directly
with those filters. The migration scope covers local synthetic assignments
and the installed paths. Retain the historical readers, operator bindings
and signed artifacts for the real-data checks assigned to PC-20.

### Assisted delivery and review

At `775f5c87` the standard automatic-tab test verified all five sign-ins
before and after gateway restart. The hands-free sale passed pause,
resume, both countersignatures and the evidence response through simulated
registration in 367.95 seconds with 264 completed executions and 349 effect
receipts. The separate interactive run using five invitations passed in
389.10 seconds with 168 completed executions and 245 effect receipts.
It retained the buyer and seller decisions and required no conveyancer
clicks. The invitation run omits automatic tab redemption, so the read
and effect totals from these scenarios are not equivalent workloads.
Both verified independent acknowledgments for both document formats,
the reopened sale snapshot, one execution per assigned decision, local
Gemma findings and the offline package cache.

In a fresh shell use the installed client settings above, the signed
assisted package and the selected local Ollama objects. The test binary
is the one built by cargo test --bin fastgentic --no-run.

```sh
export FASTGENTIC_DESCRIPTOR="$PWD/examples/house-buying-assisted/demo.json"
export FASTGENTIC_PACKAGE="$ASSISTED_PACKAGE" FASTGENTIC_LOCAL_BROWSER=1 FASTGENTIC_COMPLETE_SALE=1
export FASTGENTIC_TEST_SETTINGS FASTGENTIC_TEST_OBJECTS
FASTGENTIC_TEST_INTERACTIVE=0 FASTGENTIC_TEST_SIMULATION_PAUSE=1 "$BIN057" prepare_built_portable_package --ignored --nocapture
FASTGENTIC_TEST_INTERACTIVE=1 "$BIN057" installed_assisted_sale_by_invitation --ignored --nocapture
"$BIN057" --test-threads=1
cargo fmt --all --check
cargo clippy --locked --offline -j1 --bin fastgentic --tests -- -D warnings
cargo clippy --locked --offline -j1 --tests --manifest-path components/providers/attestation/Cargo.toml -- -D warnings
```

Earlier attempts failed before signing. Automatic login encountered
401 and 429 responses, one Ollama version probe failed and an invitation
test used Node 20 without node:sqlite. Fresh installations with Node 24
and Ollama 0.40.26 passed. No credential deadline or permission changed.
These results do not establish automatic login reliability under load.
The default CLI suite passed 97 tests with seven ignored. Formatting
and both Clippy runs passed. No performance acceptance is inferred.

Independent review by `/root/review` found no blockers for signing,
recovery and upgrade at implementation head `775f5c87`. The reviewer
checked the retained-sale and migration logs. This decision applies to
the local scope only. Hosted delivery, performance and production
cutover have separate gates.

## Local acceptance

On 2 January 2027 the owner accepted current PC-17 performance. This
closes the integrated performance gate by decision. The earlier numerical
targets and comparative benchmark series remain unverified. It makes
no change to authentication deadlines, replay limits or release gates.

The installed manual sale and assisted sales use the same webchat hash
recorded above. The manual profile requires no model. The assisted
profile used local Gemma, scoped retrieval, six private findings and
separate firm identities. Both used the common descriptor, signed
publication, five private sessions, negative authority checks, preserved
document versions, stop and reopen checks and simulated settlement.
The owner reviewed the 101 working screens. See the installed sale,
H5–H7, H18–H23, SQL retirement and retained-sale sections above.
The counts against the older 208 executions and 275 effects depend on
which reads, handoffs and verification steps the client exercises.
They are observations, not equal-work timing comparisons.

### Revised document checklist and stored policy version

The additive upgrade exercised a second isolated synthetic publication.
It added the lender letter and fixtures schedule checklist to the price
review, required a separate confirmation through the price_check
subscription, and added the required policy_version field to the
decision record. The original package remained untouched. This tests
separate versioned stores. Existing executions and data are never
silently moved to a new schema.

Use the same manual environment as the upgrade check, with a fresh scratch
directory, Node 24.18.0, the reviewed native CLI and installed release tools.

```sh
node sdk/tests/house-schema-upgrade.mjs "$scratch/schema"
export FASTGENTIC_NEXT_PACKAGE="$scratch/schema/candidate/app"
export FASTGENTIC_TEST_PRICE_CHECK=1 FASTGENTIC_TEST_SCHEMA_UPGRADE=1
export FASTGENTIC_TEST_SALE_REIMPORT=1 FASTGENTIC_LOCAL_BROWSER=1
unset FASTGENTIC_TEST_SIGNED_UPGRADE
"$BIN057" concurrent_portable_upgrade_and_pinned_rollback --ignored --nocapture
```

The run passed in 417.35 seconds. Four pending executions on each version
resumed under their original digest. The original application remained
`617877b7185078f5b07746305b3875bc188f11952975569dafe4df4095b2afa3`.
The replacement was
`0115503cb6cd8219d303162379519614e1baf69c2163bc2e301af66451c1b88b`.
Only the replacement exposed the checklist and persisted documents-v2
for both votes. Replayed confirmations failed. Browser assets and service
definitions matched byte for byte. The snapshot comparison and rollback
preceded the decisions. The separate signed upgrade run above additionally
checked detached proofs after rollback.

Local acceptance covers the synthetic application scope. PC-20 owns
customer assignments and independent operator verification. The release
workflow separately controls hosted checks, signing and promotion.
