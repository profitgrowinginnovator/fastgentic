# RD-14 demo rehearsal

The installed House Buying release is the demo path for 17 December 2026.
Its pinned publisher commit is
`7513c42a8db8101ea19f8cfaa962416015791267e050fd666f77e4fa7a231154`.
On 16 December the installed `fastgentic 0.3.0` verified the pinned
artifacts and the local Gemma and all-minilm model assets. A fresh session
started offline and its Willow Avenue landing page returned HTTP 200.
The landing page exposes five independent perspectives plus separate
funding, legal, seller, estate, advice and operator workspaces.

Use the running [Willow Avenue entry point](http://127.0.0.1:63659) while
the rehearsal supervisor is running. The retained rehearsal session is
`d5d9d3accc53c009b297dae58ee170a1`. If the machine restarts or the
supervisor is stopped, use the installed CLI to resume that session.

```sh
fastgentic demo doctor house-buying
fastgentic demo run house-buying --resume d5d9d3accc53c009b297dae58ee170a1
```

Use [Presenter scenes](../../examples/house-buying/presenter.md) to choose
the live demonstration checkpoints. The walkthrough is a guided view of
a prepared synthetic transaction. The complete transaction, model
inference, tracked DOCX changes and legal gates have their own receipts.
No funds move and registration is simulated. Keep role credentials in
their private session files and use separate browser contexts.

The live rehearsal uses the installed release's website and processes.
The estate agent recorded the synthetic accepted offer of £625,000.
All five independently authenticated browser contexts refreshed the case
and displayed the accepted price. Screenshots are in
`target/rd-14-rehearsal/` in the owner workspace.

The initial standalone JSON-render design preview used static synthetic data.
It was retired on 18 December. Its two datasets remain local design fixtures outside the release.

## Signed case status implementation

On source base `a8d35a7`, the coordinator case-status view compiled into
the application through the native CLI. Local CLI 0.3.1 and the installed
0.1.0 build both produced component SHA-256
`8d6c6d175fa2f58a86e6fe4f9e3825fabb578406762abdeab3576d60c9bf901d`.
The signed export retained the catalogue spec and both output bindings.

The checks used `fastgentic build application.json -o coordinator.wasm`
and `fastgentic export coordinator.wasm -o canonical.json` in isolated
projects with the local coordinator extension registry. A Node 24
SQLite check verified the two bound fields against the existing
coordinator query on an isolated synthetic case and confirmed that an
unknown case returned no row. The installed rehearsal release was not
replaced.

The optimized host executed the packaged signed coordinator against that
SQLite case. The existing coordinator identity read the expected case
reference, stage, accepted price and revision. A separate identity with
no scopes was denied. The first attempt with the debug host hit the
90-second test harness timeout.

The current CLI's authenticated loopback gateway returned the signed
catalogue spec and both system-of-record values through
`POST /presentation` for that execution. An unauthenticated request
returned HTTP 401. The read-only view offered no action references.
The older installed SDK gateway rejected the presentation request with
HTTP 403. Browser rendering and the professional portfolio are not
qualified by this check.

## Signed professional portfolio

The P3 portfolio component built from the local source registry with
SHA-256 `d4cae2500c515e5bc4d95497cb4bc399ae46bf50f13b32cb50c0675ffe269827`.
The signed export retained the shared paged-table and read-only detail
views. The guest build used the cached qualified WASI P3 toolchain via
`scripts/cargo-v4.py`. The SDK suite passed all 67 tests.

The signed host and a synthetic coordinator database returned 25 assigned
matters and then five, without duplicates. A different actor saw their
single assignment, while an actor with no assignments received an empty
page. Guessed case references outside membership failed. A request that
supplied an actor field failed the signed contract. A principal without
route grants was denied. The fixture also included an assignment for
the same actor in a different tenant and re-applied the membership
migration.

The updated JavaScript SDK retrieved both pages through the existing
authenticated gateway's digest-pinned record-page operation. Targeted
Clippy, Rust formatting and the native dependency and WIT boundary
checks passed. Browser integration, assignment provisioning and signed
task actions remain open.

## Signed webchat workspace

The shared workspace build uses the existing gateway and React webchat.
The house-buying JSON supplies the list and detail routes, display field
names and record key. A selected detail execution opens a digest-pinned
conversation. The signed detail view includes the active accepted offer
and the sale milestones derived from coordinator records.

The current native CLI built and exported the WASI P3 portfolio
component with SHA-256
`0193a5b903a35abb27607943a18be9b54a4984deae820b024dbabaf91b72ae73`.
The older CLI rejected the conversation declaration at schema validation.
Strict TypeScript checks and all 67 SDK tests passed. SQLite checks
confirmed the accepted offer formatting, current stage and rejection of
an unassigned case lookup.

Chromium verified two independent invitation sessions through the current
gateway and a journal-capable SQLite execution store. The conveyancer
received 25 matters, then five, and opened a signed case summary with the
accepted price and current milestone. A follow-up created a completed
turn in the pinned conversation. The estate agent saw only their single
assignment and obtained no data by guessing another reference.
The older execution store returned HTTP 422 for conversation and
execution transitions. The qualified profile replaces that store with
the journal-capable provider. The browser screenshot is
`target/rd14-live-signed-workspace.png` in the owner workspace.

## Signed document revision reads

The portfolio release now includes `documents` and `document` capabilities.
Component SHA-256 is
`b9bb0ec6ca7caee04c6069ac102b9862aa6ecec35b05d4e3ef15e61b1e1c1b8e`.
The signed document presentation selects the catalogue viewer and
binds the title and complete publication digest. The shared SDK supplies
the read-only text slot from the signed execution result.

The SQLite regression confirms pagination across nine revisions,
immutability, separation across actors and tenants, and fresh read
denial after revoking document and case grants. All 67 SDK tests passed.
The qualification fixture uses the body and SHA-256 of the Rust-validated
PMD release. Complete publication retrieval and rendered pages require
the artifact-transfer slice. Previously stored execution outputs use
the existing retention rules.

Chromium verified the signed document revision in the local shared
workspace. The conveyancer opened draft contract revision 2 and returned
to the case summary. A guessed private document on that same visible
matter was denied. A separately authenticated agent could neither list
nor read the conveyancer's document. Screenshot
`target/rd14-live-document.png` is in the owner workspace.

## Live portal design and signed timeline

Portfolio release 0.2.0 compiled to WASI P3 component SHA-256
`79ea36f828de4d7d1aa1bb512c6f8738c530bb222560e8e9e7d98797109dce6d`.
The signed case card selects the shared ProcessTimeline catalogue
component. The coordinator query supplies the milestones and active
stage. The SDK embed binds the output slot without translating case
stages in the browser.

Chromium signed in as a buyer conveyancer and an estate agent. Their
case views showed Legal checks and Exchange respectively. The browser
verified 25+5 matter paging, the icon theme control and the mobile queue
at 390 and 320 CSS px. SQL checks exercised exchange, completion,
registration, withdrawal and denial for an unassigned actor. The
document-isolation regression and all 67 SDK tests passed.

## Buyer and seller entry from the system of record

Portfolio release 0.3.0 compiled to WASI P3 component SHA-256
`908a8206799edc088e4b8622a4ceed5179152bd929c1b9347a0ed6aeda357396`.
The signed entry capability reads the authenticated principal's current
assignment and selected single-case entry. The signed summary reads the
coordinator sale stage and legal instruction records. No frontend
selector can change the authenticated party or assignment.

The focused SQLite check passed buyer, seller and professional entry,
instruction-specific next steps, tenant separation and revocation.
The document authorization regression also passed.

The native host also ran the signed buyer, seller and estate-agent
entry capabilities against the local coordinator. Buyer and seller
detail results reflected their distinct recorded instruction states.
Chromium layout checks verified that Completion and Registration stay
on one line at 1440, 1024, 390 and 320 CSS px, with all milestones
sharing one row at 1440 px. This used the built workspace stylesheet.

End-to-end party browser qualification is still open. The debug gateway
timed out waiting for the first case-entry request. The installed
optimized gateway returned the signed entry and detail results but
rejected the presentation request with HTTP 403. A separate initial
429 on concurrent case and document reads was addressed by opening the
case before mounting its documents and retrying bounded rejected reads.
All 67 SDK tests passed.

### Completed browser verification

The current local gateway completed its cold startup after the first
authenticated entry read. That request took 149 seconds in the debug
build. The following detail and presentation requests returned HTTP 200.
The installed optimized 0.3.1 binary does not contain the presentation
or execution-transition endpoints used by this workspace, despite
reporting the same version.

Four independent Chromium contexts then verified buyer, seller,
conveyancer and estate-agent sessions. The buyer and seller opened the
same assigned sale with distinct coordinator-backed next steps and
document visibility. The seller could not invoke the professional
portfolio or retrieve another case by reference. Both professional
queues opened successfully. The desktop buyer timeline displayed
Completion and Registration without word breaks. The seller workspace
reflowed at 390 and 320 px.

Screenshots are `target/rd14-live-buyer-wide.png` and
`target/rd14-live-seller.png` in the owner workspace.

## Protected PMD pages and downloads

Portfolio release 0.4.0 compiled to WASI P3 component SHA-256
`3ba58e53e3d5a1df00275cfafd60a2f30daffd15dc40168d2e205acc588cfe95`.
The current signed document receipt contains the title, digest and
page count. A separate signed read verifies current tenant, case
membership and document revision grants for each requested artifact.
The local gateway verifies the authorized byte count and hash before
returning the publication bytes outside execution history.

Chromium rendered the Willow Avenue PMD page inline in shared webchat.
Downloaded PMD, PDF and HTML matched the recorded publication hashes.
A seller on the same case without the revision grant was denied.
Revoking the buyer's grant blocked a subsequent transfer. The gateway
also rejected an altered file. The Rust digest and safe-path regression,
SQLite document regression and all 67 SDK tests passed.

The browser screenshot is `target/rd14-live-pmd-document.png` in the
owner workspace. This qualification used the current local gateway.
PMD upload, publisher qualification and signed workflow actions remain
open.

## Signed document review receipt

Portfolio 0.5.0 compiled to WASI P3 component SHA-256
`ea9f54b1e0538a9c4d996bb024255a7a2785f46350949fc4f933c79cf7e4bc40`.
The shared workspace opened the assigned review of contract revision 2.
Chromium redeemed its signed action and the workflow recorded the
reviewer and revision in coordinator SQLite. A buyer with document-read
access could not invoke the review. Replaying the action returned
HTTP 422. The SQL regression also blocked a wrong digest, a superseded
revision and a revoked grant.

The generic Flow test verified that an owner-assigned task cannot count
as independent human work. The WASI P3 build, native dependency and WIT
boundary checks, and all 67 SDK tests passed. Screenshots are
`target/rd14-live-signed-review.png` and
`target/rd14-live-review-receipt.png` in the owner workspace.
This qualifies a review receipt. Upload, independent approval,
signature, workflow cutover and full sale qualification remain open.

### PMD submission records

The portfolio includes a SQLite migration and named statements for a
matter-scoped submission receipt. The write checks the live assignment and
open request. The same digest can be retried without inserting another
receipt. A receipt lookup also checks the assignment and verified byte count.
SQLite 3.42.0 exercised separate tenants, separate actors, an unrelated case,
invalid digest and size, duplicate delivery, closed request and revocation.

The application definition binds these statements as private capabilities.
The authorizer derives tenant and actor from the execution principal. The
recorder requires an explicit principal and verified artifact metadata from
a trusted caller. Authenticated transport, caller wiring, PMD validation and
publication still require end-to-end qualification.

The local WASI P3 build with a registry scoped to the three submission
statements succeeded. Signed portfolio WASM SHA-256
`3e43ced6b7b61b44696049521571130e1b089a4f95e7654c2b3a808022f69037`.
The build verifies composition and signing. The submission capabilities
have yet to be exercised through the live gateway.

### Authenticated PMD staging through the SDK gateway

The loopback qualification used the signed portfolio digest above, the
Fastgentic SDK client on Node 24.18.0, signed SQLite provider, and
`pmd check` from upstream `ef8fe5f44ce301546aeb056d36811d461955a784`.
The upload returned SHA-256
`a01a9220f8e390910c2535282ebbb18e3c36c1a5bd5bffec0002c2debca97fdb`
for a 71,932-byte PMD contract. The SDK independently matched its receipt,
and the harness matched staged bytes and the exact SQLite receipt. Repeating
the upload kept one row. The same gateway denied a second principal (403),
a wrong matter and closed request (404), malformed Base64 (400), and invalid
PMD (422). The browser control and publication were outside this run.

SDK checks passed 67 tests and the native boundary check passed. Clippy passed
with `needless_borrows_for_generic_args` allowed for two existing findings
in `src/operations/demo.rs`.

### Browser submission in the signed workspace

Portfolio 0.5.1 exposes the first open, unfulfilled document request for
the current matter and principal in the signed detail output. The shared
composer offers a keyboard-operable file selector and explicit submit
action. The gateway checks the live request when the file is submitted.

The Chromium fixture used signed WASM SHA-256
`b31c72271f07aaa86a130bafdb8aca10fcd6a763fa1a6b3546137e9c59cdb1ef`
and workspace bundle SHA-256
`e7d49b92cfdd1efe3fcc2a9a4fca0460a36d47591aa8b29803f11d191cd8d5da`.
It selected and submitted the 71,932-byte contract in the browser. The
receipt and staged bytes matched the independent SQLite and filesystem
reads. The buyer's separate session displayed no upload affordance.
The upload button passed a keyboard check and a 390 px size and overflow
check. Desktop and mobile screenshots were captured in light and dark.
All three portfolio SQLite checks and all 67 SDK tests passed.

The pinned PMD tool rendered the actual staged upload to a one-page PDF
(11,448 bytes, SHA-256
`790e35fa7d5be9936fa069b3df36ade7cfeb04457dafc213ce86bc7092793916`)
and a one-page SVG (77,519 bytes, SHA-256
`e8ce81e4b4ad7198d4fa226c258bb0484c745ac4041590d39948eb0e72480e64`).
These were local rendering checks on the uploaded bytes. No publication
or new document grant was recorded.

### Waiting review restart

Using the same signed 0.5.1 fixture and its persistent state directory,
the SDK drove revision 2 of the sale contract to a waiting review
action. The gateway was killed with SIGKILL and replaced. The old
session received HTTP 401. A fresh session recovered the same execution,
application digest and revision and redeemed its review action. SQLite
confirmed the review was recorded and the action replay returned HTTP
422. This covered the local waiting review. The full cross-firm journey
and mixed-version activation still need qualification.

### Atomic publication records

Portfolio 0.5.2 adds a private system-of-record capability for verified
publication metadata. A single SQLite named write commits the immutable
revision, PMD/PDF/HTML/page assets, publisher access and receipt.
The database tests reject a foreign tenant, a mismatched PMD digest or
byte count, missing or non-contiguous pages and duplicate assets. A failing
manifest leaves no rows. An identical retry leaves one receipt, and a
retry after access revocation does not restore the grant.

The signed WASI P3 portfolio build passed. WASM SHA-256
`b3a080eb17462564c09936025aa3424ebacfe963f7589739d5d924f7acb4bf96`.
The automated caller, isolated renderer and signed browser publication
action remain open.

The local trusted operator harness invoked the private signed capability
with the previously uploaded PMD and its generated PDF, HTML and SVG
metadata. The signed execution completed and returned
`submitted-contract`, revision 1, digest
`a01a9220f8e390910c2535282ebbb18e3c36c1a5bd5bffec0002c2debca97fdb`.
An independent SQLite read confirmed exactly four registered assets and
one publication receipt. The harness performed the rendition staging;
automatic publication was outside this test.

### Shared browser bundle

Workspace bindings are now data in the generated entry page. The shared
JavaScript and stylesheet are compiled independently of those bindings.
The house-buying configuration and a synthetic second binding produced
byte-for-byte identical assets. JavaScript SHA-256
`485d1094cd997af0cad03010e82401f60f04e027d6ab2fffad89fc2f85ad0948`.
CSS SHA-256
`221b9d8c50edb1fdf8f3211977430d988e42d49cf2abbbf10df07b823f17783d`.
The test also verified that markup in a binding stays inert JSON data.

Chromium opened the signed 0.5.2 workspace using those assets and showed
the new revision committed by the operator publication harness. The
authenticated retrieval returned exactly the rendered PDF bytes. A
separate buyer session received HTTP 404 for the same artifact.
The owner removed live network and travel integration from RD-14 acceptance.
The synthetic comparison still verifies that workspace bindings do not
change the shared assets.

### Release qualification blockers

The signed JSON-only 0.5.3 candidate changed the case heading and the
existing review action label. The local operator approved registry revision
2 with all 12 portfolio routes. Approval succeeded in 238,032 ms. The
subsequent resident SDK request aborted before the gateway reported
adopting revision 2. The baseline review was waiting when approval ran.
Mixed-version completion and UI adoption are unverified. This run used the
debug native gateway and the local development signing key.

The RD-14 public demo manifest currently launches the native conveyancing website worker, while
the shared case workspace launches from a prepared SDK profile. A fresh
single-command replacement launch and full cross-firm business parity are
still required before retiring that worker or archiving the brief.

### Successful activation retry

The first run staged the same WASM once for every route before activation
could publish its compiled cache. The kernel now reuses the first verified
component within the unpublished batch. Each route still verifies its own
release envelope, grants and resource policy. Compiled code remains private
to the batch until the full version map commits.

The same twelve-route debug fixture approved revision 2 in 34,639 ms
(previously 238,032 ms). On one continuously running gateway the new
case heading and new review action label appeared under the candidate
digest `e665ec2f52032f66d8ee1d981cc030a9ae273b34f93c88dcd06e25dce68f1193`.
A waiting review retained its old action label and completed on baseline
digest `b3a080eb17462564c09936025aa3424ebacfe963f7589739d5d924f7acb4bf96`.
The frontend JavaScript hash matched before and after. The test changed
the existing action and heading via JSON and did not add an independent
approval step. The host and kernel passed strict Clippy, native boundary
and WIT-copy checks.

### Independent approval

The signed 0.6.0 portfolio build
(`7592905e43634d3cc60595b4beba35b6e638cc026a40bf9539cf6eb8157571e3`)
offers a revision-bound approval action. Its opening statement returns an
explicit eligibility result so an ineligible publisher exits before a
human task can be offered. The write checks the live publication, assignment,
approval task, revision grant and exact PMD digest again. SQLite tests
cover submitter and publisher exclusion, a wrong digest, replay of the
write and supersession.

A two-principal live SDK run denied the publisher's own attempt and its
attempt to redeem the buyer's action, then recorded the buyer's approval
against the exact published digest. An independent database read
confirmed one decision. All four portfolio SQLite checks and 67 SDK
tests passed.

The shared workspace has task bindings for review and approval. Browser
qualification remains blocked. In repeated Chromium runs, the SDK
observed a document or workspace entry read in `unknown-effect` after its
SQLite call, and the browser could not reach the approval control. The
fixture was isolated to verify the approval write separately. Cryptographic
document signing remains a separate acceptance item.

### Replacement demo and browser approval

A fresh browser run reproduced the document read failure with the original
approval lookup. The named read now reuses its outer assignment, grant and
document rows and checks the approval and publication directly. The signed
WASM digest was unchanged. SQLite tests verify task visibility for the
independent approver, denial for the submitter/publisher and disappearance
after approval. The live Chromium run opened the submitted revision,
displayed its signed approval task, redeemed the action, and confirmed one
receipt against the exact published digest in SQLite.

The repository's demo entry now points to the signed workspace. The
legacy package and launcher still supply the full DOCX, legal inference,
cross-firm and settlement journey. The new prepared SDK profile does not
yet replace those features or the one-command packaging lifecycle. Legacy
source and historical releases remain needed until equivalent qualification.

### Isolated PMD renderer feasibility

PMD upstream `ef8fe5f44ce301546aeb056d36811d461955a784` failed to link with
the repository's external WASI SDK linker because the component encoder
could not find `cabi_realloc`. The pinned Rust nightly's self-contained
`wasm32-wasip3` linker built it offline. The result, SHA-256
`d617efd9931b55abd932ebc59268bdfafe94f7535d0bd6fb5a0ce80ad64096d3`,
exports `wasi:cli/run@0.3.0`.

An isolated Wasmtime 51.0.1 probe mounted only a read-only input directory
and a writable output directory, with network disabled, a 64 MiB linear
memory limit and a 100 million fuel budget. It validated and rendered the
actual 71,932-byte submission to PDF and SVG. Both output digests matched
the native renderer results above. Cold compilation and processing took
29.37 s (check), 28.14 s (PDF) and 28.43 s (SVG). These are development
probe timings.

The renderer command does not export the Fastgentic application ABI.
The signed runtime requires its describe, export-definition and async step
exports. A reusable signed renderer provider or reviewed adapter must
connect the isolated rendering result to the publication action. The probe
does not expose a gateway route or write application records. Publication,
the complete cross-firm run and legacy retirement remain open.

### Signed PMD provider

`components/providers/pmd` implements the normal Fastgentic ABI with
the PMD implementation pinned to its upstream commit. It builds offline
from a warmed local Cargo cache with the repository's external WASI
SDK linker and shared export build script. The repository source built
and signed as SHA-256
`70c6f4e0c75c8bb1b40302574ee2b151510928890c86109d857b9350c2ad771e`.
Fastgentic loaded and invoked the provider. Its PMD, PDF and SVG digests
matched the upload and earlier isolation check. The HTML digest was
`adb92e5be13cceb026c36eb830298fc0bffdcfc4076ed6a9b15d8313ac28351b`.
An independent read matched all four reported digests and sizes.

The provider returned `exhausted` at the default 10 million fuel
budget. It succeeded in a separate test host with 200 million fuel and
a 60-second timeout. The 29.10-second cold invocation includes Wasmtime
compilation. Fuel is currently deployment-wide. This test grants no
browser access to the renderer and publishes no business revision. A
route-isolated budget, durable staging reconciliation and caller wiring
remain open.

The same signed host denied a principal with input access and invoke
scope that lacked the output scope. Rust formatting, the native
dependency boundary and canonical WIT copy checks passed.

### Renderer fuel isolation and staged file integrity

The host now admits per-route fuel overrides for explicitly declared
infrastructure routes. It rejected an unknown route in the qualification
deployment. A 200 million fuel override for the PMD provider successfully
rendered the 71,932-byte contract with the ordinary global defaults and
unchanged enclosing deadline. The four outputs matched the earlier
digests. The trust boundary is proposed in ADR 0045.

A synthetic incomplete digest object reproduced a conflict with the prior
provider. The provider now writes and syncs an attempt-specific draft
before atomically linking it by digest with no overwrite. A fresh signed
run of `c1e255f20e14cacd3a46078737b4daa0c4c1bd2f0666e376956c6ca8fcf86c79`
produced all four expected outputs in 48.46 seconds cold and left no
partial files. The run used the debug host. Rust formatting, strict host
and kernel Clippy, native boundary checks and WIT-copy checks passed.

The local provider receipt still precedes the application's publication
transaction. A gateway-driven publication flow requires bounded staging
and a recovery path for interruption between those operations. Neither
local qualification publishes a document or retires the legacy launcher.

### Renderer receipt recovery

The signed renderer writes a private, atomic manifest after installing the
renditions. The receipt key includes format-contract version, tenant, actor,
source digest and byte count. Its read-only recovery operation verifies the
manifest shape and every named file before returning the original receipt.

Signed WASM `a93bf6c025bb167a2252bb7ff508756232a290e9106ab7587a4f91b6d32d0d54`
rendered the same contract under the scoped host budget in 33.29 seconds
cold. A separate host process recovered a byte-identical receipt. Changing
one PDF byte in the disposable fixture caused a conflict on recovery,
without repairing or rerendering it. The signed renderer build used the
offline lockfile and the repository's WASI P3 toolchain.

This proves independent receipt recovery after process exit. The
execution store's Reconcile operation requires the original execution,
effect ID, input digest and an attestation from a principal with
execution.reconcile scope. The gateway currently has no scoped path to
correlate those values with the verified renderer receipt and resume the
publication. No automatic replay or publication was run.

### Signed publication and restart after the renderer receipt

Portfolio 0.7.0 (WASM SHA-256
`86cb2c1339016d92f8438209479f4eca8b6f6a72c37a73cd25a282df02d676d9`)
now connects the publication authority and exact submission read to the
signed PMD renderer and the existing atomic publication transaction.
The renderer was pinned at
`d04e9917181408c93c9e3dfc33dc7549ef1fb4718505230dc05e0a89ea8ba54b`.
Only the application workflow was exposed through the test SDK profile.
The gateway denied a buyer who had the invoke scope but lacked publication
authority. The assigned publisher completed revision 1. Independent SQLite
and filesystem reads matched its four assets and one receipt.

A second signed publication was driven to the boundary after the durable
renderer effect receipt, before there was a publication row. The gateway
was killed with SIGKILL. A replacement gateway resumed the same execution
and committed revision 1 with exactly one receipt and the four matching
assets. This qualifies a restart after the effect receipt was durable.
A crash before that journal receipt still needs a scoped reconciliation
path. The local SDK profile also has no browser publication control.
All four portfolio database checks and the native build passed.

### Browser publication and JSON-only approval upgrade

Portfolio 0.7.1 SHA-256
`d1a4218914218d3d97d77486cdc9cffd1b56fa32ef5a6cc2af88c2594fccf0da`
adds a signed case publication task and a human confirmation with a
catalogue receipt component. A browser in the buyer conveyancer session
opened the assigned task, confirmed it and saw the exact digest. An
independent read verified one revision and four digest-matched files.
Returning to the case removed the completed task. The publisher role
association, neighbouring role denial, and completed-task visibility were
checked against the SQLite named statements. The desktop signed screen
was captured. Full responsive, accessibility, and human design review
remain open for the release.

The mixed-version fixture first opened a waiting 0.7.0 review. The same
resident gateway then adopted the JSON-only 0.7.1 application after
operator approval in 32,536 ms. The new publication waited for its new
human action and exposed the receipt component. Both executions completed
on their original digests, using the same frontend SHA-256
`65c8bcbb2b5a9e33b4d2296a2aadf8facac8c2cd12d43f10996097417c34f4c9`.
Both named case queries were installed and the fixture preauthorised
their SQL scopes. The old statement keeps its output shape for waiting
or retained releases. All 67 SDK tests and four portfolio checks passed.

The remaining recovery gap covers a crash before the runtime records
the renderer effect, distinct from the verified restart after that
receipt. The renderer can verify a staged receipt, but there is no
qualified scoped operator path for attaching it to the exact unknown
effect in this workflow. The full replacement sale and one-command
release packaging still need qualification before legacy retirement.

### 18 December 2026 local qualification

Local working tree on redesign/rd-10-parity, base a8d35a7. Node 24.18.0,
Playwright 1.61.0 with Chromium headless shell 1255, axe-core 4.10.3.
The fixture uses synthetic accounts and a development signing key.
No production identities, title transfers or payments were involved.

The five perspectives opened signed 0.7.1 in separate Chromium contexts.
Buyer and seller opened their individual case. The two conveyancers had
different authenticated identities with synthetic assignments to the
same 30 matters. Both paged through 25 and 5 and returned to the first
case. The estate agent used a separately scoped queue. This establishes
authenticated views only. The seller conveyancer had no shared documents
in this fixture. It does not demonstrate an independent firm's signature
or delivery of an A2A handoff.

The initial cold browser attempt timed out after 200 seconds. Repeating
on the loaded host passed. Each of the five overviews was captured in
light and dark at 1440×900, 1024×768, 390×844 and 320×700. The 40
reports in local target/rd14-design/audit.json showed no axe violations
and no page-width overflow. Browser evidence is local. No approved
visual diff baseline, manual design acceptance or full signing journey
is claimed. The release must also handle cold start reliably.

The crash test is isolated to a disposable signed profile. The probe
binary is built separately using the fastgentic-kernel/crash-probe
feature. The target filter applies to the after-effect probe only.
The normal binary has no crash instrumentation. Run the test scripts
with Node 24, an absolute fixture directory and an isolated state store.
The fixture contains project/deployment.json, profile.json and private
test invitations under project, the pending publication request and
an authorised publisher. Its state envelope grants execution.reconcile
to an independent operator only. Never expose that identity via the SDK.

1. Run sdk/tests/publication-crash.mjs PROBE ROOT WEB. The instrumented
   gateway receives the publisher's signed confirmation and is killed
   between pmd_render returning and receipt journalling.
2. Start the ordinary SDK gateway with the same project, private principal
   digests and web assets. Save its loopback URL in ROOT/url. Run
   sdk/tests/publication-recovery.mjs observe ROOT HOST. Let the lease
   expire naturally. Inspect the unknown effect before taking action.
3. Stop this gateway before running the reconcile phase. The two hosts
   cannot simultaneously own the same mounts. The offline route verifies
   the staged manifest under the original principal. The operator supplies
   the recovered bytes with an attestation bound to their SHA-256.
4. Restart the normal gateway, update ROOT/url and run the complete phase.
   The test reads the synthetic databases independently for verification.
   No SQL repair, forced lease update or retry of the renderer is permitted.

In this run the crash left execution resident-32848-1797596532398683000,
effect 1:4.0 in intent with a null receipt. After lease expiry normal
resume returned waiting on effects. The renderer input digest was
8ad7d45f531b0b6c1ae2d5dabfc37e54e338a8248d3eb028c9b96cc375df5cec.
An attempted concurrent operator connection failed with exclusive resource
unavailable. The gateway was shut down for the offline step. No publication
had been made. The provider returned a verified PMD, PDF, SVG page and
HTML manifest. The store identity was denied reconciliation.

The independent operator's mismatched input digest was rejected.
The original digest and recovered bytes were accepted once, restoring
the execution to runnable at revision 15. A duplicate was rejected.
The outbox contains one effect-reconciled event. The recorded attestation
is 734b403e039c54240e8320165f6da18365713ef59324e07a9a2f74ad7d72c656.
Recovery depends on an intact verifiable provider receipt. If the receipt
is absent or the file hashes disagree, leave the effect unresolved.
The recovery test exercises trusted offline operator access. It adds no
public reconciliation route.

The shared invitation file picker uses the existing local token exchange.
The rebuilt web bundle and an unrelated test binding produced identical
app.js SHA-256 402d03fc3156d23809b70b01a55cd9ba4d152cd5eef13c090929f6b4b8756523.
An initial mixed-version rerun hit HTTP 503 on cold entry before the
candidate activation. This was under severe host memory pressure.
The SDK test suite passed 67/67 again. All four portfolio statement
checks, cargo fmt --all --check and git diff --check passed.

The final restart's read-only entry request timed out after 285 s before
the SDK attempted resume. The isolated test service was stopped. The
machine reported 24,318 MiB of swap in use out of 25,600 MiB alongside
other builds. This is an observed constraint, not a diagnosis of the
timeout. The recovered execution remains runnable at revision 15.
Keep the existing state and run only the complete phase on the next
normal gateway. Do not issue another reconciliation or start another
publication. The updated invitation-file browser run did not start.
The new bundle still needs a successful mixed-version rerun. The earlier
40 overview checks used the preceding sign-in form.

The full sale remains blocked by capabilities outside the signed
portfolio routes. In particular the shared application cannot yet issue
signed cross-firm handoffs, perform tracked DOCX countersigning, complete
the legal and funding decisions or drive the fraud and settlement gates.
The coordinator and existing worker remain necessary for those behaviours.
Retire the old package only once the replacement passes those scenarios
through the shared gateway. RD-14 remains open.

### Signed settlement and registration, 18 December

Portfolio 0.8.0 WASM SHA-256
`e4e0a547d1afbee7c1b42a363f223f6f34bda669d756295aa1bc1e1332894b7d`
ran through the shared workspace. Chromium confirmed exchange and
completion as coordinator, key release as estate agent, then simulated
registration as registrar. All four executions completed at the same
application digest and the corresponding coordinator and decision rows
matched on case, revision, event and evidence. The resulting stage was
Registered. Upstream legal evidence, participants, agreed date, balanced
settlement, funds confirmation, date arrival and event mandates were
synthetic test inputs. This does not qualify legal signatures, funds
movement or cross-firm verification.

An initial page check raced the transition from page one to the loading
state. The browser now waits for CASE-30 before counting page two. A
later request returned 422 and the state volume had a rollback journal,
a lock directory and a running detail execution. The cause of the
interruption is unconfirmed. After stopping the gateway, the database
and journal were copied together to an isolated directory. SQLite
integrity_check returned ok and all 40 executions were retained. The
new gateway recovered the journal and answered the first entry read
in 125013 ms. The original volume was preserved. This manual exercise
does not establish automatic crash recovery.

The invitation file picker and both professional queues passed a rerun
of sdk/tests/house-workspace.mjs. The local target/rd14-settlement-overviews
directory contains 40 screenshots and audit.json with no axe findings or
page overflow. The four action screenshots are under target/rd14-settlement.
A second sale acquired a payment hold after the exchange confirmation
opened. The wrong principal and replay were denied. No exchange or audit
row was written, but the 0.8.0 failure was classified as an unknown effect.
The 0.9.0 definition instead uses a conditional write, a typed result
in the same transaction and an explicit flow rejection.

The ordinary build subprocess timed out twice at 240 s. The standalone
fastgentic-compiler build command succeeded with RAYON_NUM_THREADS=1
using the same qualified tools and a private registry with the added
named query and nested call permissions. The test used package-profile
to sign each route under the local development trust root. The test
profiles did not enable PMD rendering or public publication. The SDK
gateway and component catalogue were unchanged across participants.

### 18 December 2026 — recovery and mixed-version rerun

Local changes over redesign/rd-10-parity at
`a8d35a70f390378738659480b5a2c2909a4fe82b597c09674b1a4a80009553d6`.
These results supersede the earlier interrupted attempts above.

* After restarting the normal gateway, ran only
  `node sdk/tests/publication-recovery.mjs complete ROOT target/debug/fastgentic-host`.
  Entry returned HTTP 200 in 87,080 ms. Execution
  `resident-32848-1797596532398683000` completed from the previously
  reconciled revision 15. The recorder found one reconciliation event,
  the operator attestation bound to the recovered receipt, one publication
  and four matching asset rows. Byte hashes and file modification times
  were unchanged. No second renderer call or reconciliation was requested.
  This closes the tested interruption before journalling with an intact
  provider receipt. A missing or corrupt receipt still requires investigation.
* `node sdk/tests/house-upgrade.mjs ROOT CLI WEB` passed on the current
  shared bundle, SHA-256
  `b2a09bf40811072b82718f525a2cd5d63d0c0fb40377b1686238cfb58c235c84`.
  Entry took 88,144 ms. Operator activation took 32,690 ms. Registry
  revision 2 retained the 0.7.0 review on
  `86cb2c1339016d92f8438209479f4eca8b6f6a72c37a73cd25a282df02d676d9`.
  New work ran on 0.7.1 with a new approval and receipt as described above.
  Both finished. The SDK exercised the gateway and checked the served
  frontend bytes. This test covers compatible grants already provisioned
  for both releases. It does not test adding a provider during cutover.

### Revised sale and private buyer funding

Signed portfolio 0.9.0 SHA-256
`c0794ad59732b19cf9deb33d2b1ccbda06a7a7a2418c8147144e658f400bda95`
and funding_review 0.1.0 SHA-256
`e4c9b46eff3e7d8dd8c9e387f6864f1b547c09166d34976e4743e7019d98c05c`
ran on one resident SDK gateway with distinct coordinator and buyer firm
databases. The operator supplied named statements and the appropriate
signed grants with package-profile. The new task binding requests just
the selected case through a signed read. The application rechecks the
authenticated assignment and exact evidence on write.

The 0.9.0 price-only fixture completed both consents and four settlement
decisions. All 66 effects had receipts including the second sale with an
intervening hold. In the first integrated run the three funding decisions
persisted, then a test incorrectly expected a funds column on the readiness
receipt. The test now sums independently confirmed evidence. The saved
case had three sources totalling 62,000,000 pence. Continuing from that
point reached registration and blocked the second sale with all 115
effects receipted. No decision was replayed.

`node sdk/tests/house-workspace.mjs ROOT OUT AXE` passed on the funding
bundle for five independently authenticated roles at 1440, 1024, 390 and
320 pixels, light and dark. See target/rd14-funding-overviews/audit.json
and 40 local screenshots. No axe-core 4.10.3 findings or page overflow
were reported for those overviews. Human acceptance and screenshot
regression comparisons across all interactions remain outstanding.

### Record provider qualification

The records guests built and passed Clippy with the local P3 toolchain
and `scripts/cargo-v4.py` using `--locked --offline -j 1 -p fastgentic-records
--release --target wasm32-wasip3 --bin validate-records --bin sor-runtime`
and `-- -D warnings` for Clippy. The inventory fixture under
sdk/tests/fixtures/inventory compiled with the same guests and an isolated
registry allowing fs:sql, invoke:warehouse and sql:stock. Removing the
invoke grant made sandbox lowering fail. The signed stock component
`b96f24019c6e07abb69b3978b5eb7976611403c97269fadcb9395816994c34b6`
ran with an independently mounted warehouse database. An initial offline
deployment without a durable execution store returned denied. With
a separate store, `fastgentic-host run DEPLOYMENT picker stock
inventory.stock@1 INPUT` for SKU A completed with quantity 17, excluding
71 in another tenant and 31 assigned to another actor. The portfolio
continued using the default SQL route.

Node 24.18.0 passed all six portfolio SQL checks, the private funding
review check and all 67 SDK tests via npm test in sdk. Native boundary
checks passed with P3_DEV_ROOT pointing to target/p3-tools. Gitleaks
8.30.1 reported zero findings. Formatting and git diff --check passed.

### Clean integrated rerun and acceptance boundary

Before the first task the disposable buyer firm database received the
updated funding_due view. A nonzero gift now also requires the reviewed
digest to equal the assigned proof. The negative SQL test changes the
assignment while retaining the old clearance and verifies denial.

After a 73,554 ms entry read, ran `node sdk/tests/house-settlement.mjs
ROOT OUT` then `node sdk/tests/house-hold.mjs ROOT` without a test
interruption or resume. Chromium confirmed the buyer and seller decisions
on the change from £625,000 to £620,000. The assigned reviewer confirmed
a £500,000 mortgage, £95,000 savings and £25,000 gift. The coordinator
confirmed exchange and completion. The estate agent released keys and
the registrar recorded simulated registration. The coordinator ledger
has all four events for CASE-01 revision 2. CASE-02 recorded no exchange
after the alert. Wrong-principal and replay attempts failed. The gateway
recorded 84 completed executions, one expected invalid-input failure and
115 receipted effects. Nine screenshots are under target/rd14-sale-final.

The test starts with a synthetic accepted sale and a proposed revision.
It supplies the proposed terms, firm price handoff, gift clearance, legal
attestations, agreed date, settlement figures, mandates, confirmation of
funds, clock and alert. It uses no real money or land registry. The
coordinator cannot independently verify a firm's evidence from a digest
alone. Do not grant a private record route to another organisation to
bridge this gap. The next acceptance test must replace the fixture writes
with signed delegated handoffs, reject revoked senders and mismatched
revisions, and show one delivery across restart. Independent tracked DOCX
review and countersignature, live permissioned retrieval, outstanding
enquiries and date negotiation, fresh launch and design acceptance
still prevent retirement of the legacy package. The RD-14 owner retains
the old worker until those equivalent behaviours pass in the new workspace.

### 18 December 2026 — live evidence research in the shared webchat

Working tree over a8d35a70f390378738659480b5a2c2909a4fe82b597c09674b1a4a80009553d6.
The signed application in examples/house-buying/knowledge/review uses
the existing SoR, flow and advisory guests. The operator supplied a
scoped registry and signed profiles using the development trust root.
The SDK served the same gateway for both conveyancers. The test used
a disposable prepared profile, with no publication privileges for the
research reviewer. No legacy worker decided the review.

* Verified local model pins with `node examples/models.mjs both`. The
  model service ran in local-only mode. After checking each document ACL
  and hash in the knowledge manifest, the custodian used
  `fastgentic-host run INGEST ingest policy-index local.policy-index@1 INPUT`
  to index the property form and title register. Both returned version 1.
  The qualified infrastructure SHA-256 was
  `44697a70ab49499692b793e3ebc405f59d5e6ba14b9b410d436cf66a1fba3bac`.
  MiniLM generated the embeddings. The advisory worker retrieves the
  two exact versions for CASE-01. This is not a semantic search test.
* The P3 advisory-runtime build used the qualified cargo-v4.py wrapper
  with `build --locked --offline -j 1 -p fastgentic-ai-capabilities
  --release --target wasm32-wasip3 --bin advisory-runtime`. Compiled
  with fastgentic-compiler build and signed with package-profile.
  The 0.1.0 application SHA-256 was
  `93e1638ed999f6a503584e9f27066211ebeeb3c6b2d81b4d53fe642a8a369691`.
* The first question returned a draft identifying missing evidence.
  The first follow-up stopped at a runnable step. The reusable webchat
  now supports opt-in bounded continuation with the current revision.
  It retains the accepted turn on a resume failure. The task's configured
  message field receives the follow-up while the matter key stays fixed.
* A test attempted to read SQLite during the provider transaction.
  The read-only connection failed and the browser closed. After shutdown
  an outstanding journal and lock remained. Preserved the source, copied
  the database and journal together into a fresh test volume, then ran
  SQLite integrity_check, which returned ok. The snapshot retained
  23 completed, one runnable and one running execution. The latter
  retained a draft intent. Neither interrupted request was reissued.
  The test now waits for terminal UI state and network idle before
  inspecting receipts. Automatic recovery after client disconnect is
  still unproven. The renderer reconciliation result is a different test.
* Entry reads took 161,063 ms initially and 155,896 ms on restart.
  `node sdk/tests/house-research.mjs ROOT OUT` verified the draft,
  follow-up and absence of the task from the seller firm's workspace.
  The model receipt contained a title-register citation at version 1,
  positive token counts and the pinned Gemma 3 digest. The UI displayed
  the first cited record, which was the property form. The original
  assertion that the title register must come first was incorrect.
  `node sdk/tests/house-research-access.mjs ROOT --revoke-fixture`
  denied private routes, seller access, a different case, stale
  revision and the revoked reviewer without increasing index or model
  call counts. The revocation test covers new requests only.
* The initial screenshot showed an incomplete generated sentence and
  history omitted prior draft text. The next definition requests a
  shorter sentence and names both checked documents. The shared workspace
  now maps an explicit reply field for earlier turns. The model can still
  produce a flawed draft. No generated answer is accepted as legal proof.

Independent authority is the next hard boundary. The old coordinator
requires two distinct keys, a matching current settlement dossier,
a valid expiry and an independent counterparty acknowledgement. A digest
in shared_fact alone does not establish this authority. See the
[proposed decision](../adr/0047-independent-approval-delivery.md).

### Fresh research test profile, release 0.1.1

Compiled and signed the shorter instruction and revised catalogue rows.
WASM SHA-256
`edce93156a13820267df03ec169f37b539e20fa3bd93649cfc6fef61658a960e`.
Shared app.js SHA-256
`df44a781ebc2a37dc003d44e408f39179f871792ee16d42f014ca3e008f652a8`.
The new synthetic profile used a clean execution database and the
existing read-only index. Entry returned HTTP 200 after 153,341 ms.
The original question and answer stayed visible after a new question.
Both model outputs were complete sentences. The follow-up receipt
included the title register. The test checked the rendered text against
the actual model response and verified the previous reply was visible.
The displayed first citation is not the full list. Screenshots are in
target/rd14-legal-v011/draft.png and follow-up.png.

Both browser roles and all negative access checks passed. The final
journal recorded 17 completed executions and three expected failed
requests. All 37 effects had receipts including four index reads and two
model calls. No pending or unknown effect remained in this new profile.
Both test processes were stopped. The interrupted earlier volume was
preserved separately. The 68 SDK tests passed including the unrelated
invoice binding test. Eight SQL checks, strict P3 advisory Clippy, native
boundary, WIT and whitespace checks passed. Gitleaks 8.30.1 scanned 3096
files with no findings. This was a desktop Chromium test. Mobile, dark,
accessibility and human review were not repeated for this research UI.
A prepared test profile does not qualify a fresh user installation.

## Detached document signatures, 18 December 2026

Local changes against a8d35a70f390378738659480b5a2c2909a4fe82b597c09674b1a4a80009553d6.
The signed document_signing 0.1.0 application and WASI P3 test provider
use existing human decisions, per-principal scopes and private nested
calls. A trusted operator supplied two revisions each of DOCX and PMD.
Both PMD files passed pmd check. Each signer has a separate read-only
key mount and separate copies of the files. Sharing even a read-only
mount failed the host's exclusive directory check.

| Component | SHA-256 |
| --- | --- |
| Signing application | 8d95896d4de35d4902f501d076ab065df942d9eacebfe258a218c3c84e5d5eef |
| Attestation provider | f09ce57e6914bfe8c0caa58b75aea04f9271ec66fab0daae793e5c7b9df50185 |

Node 24.18.0 verified the exact Ed25519 proof bytes, two source hashes,
principal pair, keys, resource, offer revision, format, purpose, intended
recipient, expiry and first proof hash. The direct provider test and
the independent application tests used synthetic keys. The offline
host test used a separate database and restarted after every step.
All four runs waited at revision 8 and finished at revision 21.
The first successful Chromium run on the same assignments gave identical
receipt hashes to the offline workflow.

| Format | First signer | Countersigner |
| --- | --- | --- |
| DOCX | 527ec77933741f58bd790dd8c3b484c6858b8a9f12917f7d3c1972520e76fec2 | ea2cee17945336c6ccad97f4d5fc4bc2e19bbbbfc2bb7d2359bc8fe191bea060 |
| PMD | b8e72b5611855b071b6e4a46893ef843b52e41c19a1acbfea046b5cc977d2ca2 | ac4cb1db66a0e6728b09f847d7486b38a3aae410615f6ff5c05d843a4b8f9759 |

Run node examples/house-buying/signing/check.mjs for SQL ordering,
revocation, payment hold, stale offers, replay and cross-format rejection.
For the release-host commands see examples/house-buying/signing/README.md.
The fresh offline fixture generator was separately checked with a signed
signature_tasks read. The full restart run used the earlier prepared
profile. Provider native tests included unrelated invoice bytes. Strict
wasm32-wasip3 release Clippy, rustfmt, native dependency and WIT checks
passed. The native test build warned about the guest-only wit-bindgen
dependency. All 68 SDK tests passed.

Initial cold gateway reads failed twice with HTTP 503. After competing
builds subsided the same entry returned 200 in 127864 ms. The first
browser workflow had eight HTTP 422 responses for attempted message
reads on structured tasks. Webchat now omits message reads and composition
for action-only tasks. No new conversation privileges were granted.

### Browser rerun with fresh test keys

The scoped guest dependency removed the native warning. Rebuilding
produced the same provider SHA-256. The final web bundle was
e977629fa6cabcba83b11bb193aba5308dd58b84756287ccab513b7652211743
for both the two-task fixture and the full portfolio definition.
Only the isolated signing configuration was run in this browser test.

The first entry succeeded in 102390 ms. Four separate Chromium contexts
passed sdk/tests/house-signing.mjs with no HTTP error responses. The
execution journal contained 37 completed executions, 61 effects and 61
receipts. These included eight eligibility checks, two author attestations,
two peer attestations and four writes. No pending effect remained. All
nine SQL check scripts passed. Gitleaks 8.30.1 found no issues in 3116
source files.

Fourteen screenshots in target/rd14-dual-signing-v2 record the requests,
receipts and countersignature views at 1440x980 and 390x844, light and
dark. The page width checks passed. No automated accessibility audit,
pixel comparison or human design sign-off was performed for this change.
The long hashes wrap on mobile. Neither the signing fixture nor the
test-only setup client is a fresh installation of the full sale.

The user still needs separate access to the source files. The task shows
the hashes and format. The existing submission and publication path
handles PMD only. Adding DOCX requires a matching validator, authorised
file delivery and tracked revision review. Keep the previous document
workflow until these checks and the independent firm delivery described
in ADR 0047 pass. No settlement mandate was issued from these receipts.

## Local review, import and delivery qualification, 18 December 2026

Base a8d35a70f390378738659480b5a2c2909a4fe82b597c09674b1a4a80009553d6
plus the local RD-14 work on redesign/rd-10-parity. Node 24.18.0,
Chromium headless shell build 1255 and axe-core 4.10.3 on macOS arm64.
Use the [test procedure](../../examples/house-buying/signing/delivery/README.md).
The runtime, SQLite and portfolio guests, pinned PMD tool, protocol guest
and local compiler are development inputs. No published package was used.

* Independent review found reviewed bytes in the first two fixture images,
  assignment expiry derived at image creation, an upload prompt on revisit
  and an 8 KiB DOCX comparison ceiling. The earlier 74 completed executions
  and 98 receipts per session therefore prove only the preloaded path.
  The revised images contain only original documents. Synthetic task
  insertion is a separate test-only step after native factory creation.
  It takes the expiry from the materialised session. An experiment sharing
  one reader directory returned 422 on first entry. Separate read-only
  directories are required and the gateway populates them on valid import.
* The signed task query now returns import status. The JSON binding
  reopens the comparison after import. The paired reader checks original
  and revised SHA-256 values and reconstructs predecessor paragraph text.
  The standalone reader retains the 8 KiB limit. The paired path allows
  256 KiB archives, 64 entries and a 64 KiB main XML part. The Chromium
  test house-docx.mjs passed for an unrelated delivery date change in a
  larger archive and rejected changed baseline text and a wrong digest.
  Neither the Word nor PMD comparison covers every possible visual edit.
* The PMD revisit initially timed out. Subsequent entry returned 422.
  After the service stopped, the execution database and hot journal were
  copied together. Integrity check passed on the copy. One documents read
  was Running with a SQL intent. Both imports and the DOCX pair were
  committed. The original state directory was preserved. No interrupted
  effect was manually replayed. The SDK HTTP handler now retains the
  connection permit through bounded host dispatch on client disconnect.
  Recovery of a stopped process still requires separate reconciliation.
* The first receiver test needed its own execution journal for nested
  file grants. After correction a separate A2A receiver accepted both
  proof pairs, rejected altered IDs and returned stable acknowledgements
  after restart. The signed snapshot sender recorded both acknowledgements
  with zero pending tasks. Initial sender and receiver totals were 4 and
  6 completed executions, respectively, with 12 and 4 effect receipts.
* Removed the standalone rd14 design prototype after moving its two
  shared JSON inputs to prototypes/webchat. The retained prototype build
  matched the earlier HTML, CSS, JS and rendered document bytes. The
  generated fixture differs in source comments and generated names.
  The legacy signed full-sale package remains the fallback for existing
  sessions pending functional parity and migration.

Local SHA-256 values for the revised candidates

| Component | SHA-256 |
| --- | --- |
| document_signing 0.2.1 WASM | c20b69235c153e049ecb8a3442aefb60c389367f6e471f4d56e4c1babe37e247 |
| Workspace app.js | 7d7ed10a38aaa1a1a164ae75778ecdcf9b1fcca82747c691b02ba94d5e70050e |
| receipt_delivery 0.1.0 WASM | 71d2f5ac408ca46d7caa568f4cae82427742e52fe2c2a0cd3f9f9eee4820463f |
| A2A adapter | 96068c711db36b8ba9274f4669eaa7df0ca39f5b697247883c0b81f80c000d0b |

### Reruns with isolated reader mounts

* The copied journal reopened in 71,185 ms. The browser test in resume
  mode independently verified the two persisted DOCX proofs before
  continuing the PMD review. Neither upload was repeated. Both PMD
  signatures passed. The test then interrupted a fresh, read-only entry
  request when the execution lock appeared (house-disconnect.mjs).
  The following read completed in 191 ms. The stopped snapshot contains
  96 completed executions, 120 effect receipts and the one original
  interrupted documents read with its SQL intent.
* A separate empty session using the revised gateway took 72,069 ms to
  complete the first entry read. Five invitations opened the correct
  workspaces. Only the buyer conveyancer could begin signing. Both
  browser uploads matched all four stores and both signers' downloads
  byte-for-byte (5,506 bytes DOCX and 71,514 bytes PMD). Returning to
  either review showed the comparison without an upload prompt. Four
  detached proofs verified. All 84 executions completed and all 108
  effects had receipts. No unfinished work remained in that new journal.
* Of 25 screenshots in each run, 21 were identical. The four receipt
  screens contain different proof fingerprints with new session keys.
  Both sets passed 15 axe scans each for WCAG 2.0 and 2.1 A/AA tags.
  Human design review is still required.
* Local checks passed with npm test in sdk (68), node
  examples/house-buying/signing/check.mjs, cargo test --locked --offline
  --bin fastgentic sdk_server (4), cargo clippy --locked --offline --bin
  fastgentic -- -D warnings, scripts/check-native-boundary.py and
  scripts/audit-source.py (Gitleaks 8.30.1, zero findings). The CLI
  build included existing local demo status work with two needless
  borrows corrected. That unrelated file is outside the RD-14 patch.

### Lost-response exercise

The independent client discarded the first successful A2A response for
each pair from the recovered session. A test observer checked durable
inbox contents. The client verified the pair remained pending through the
signed sender and retrieved an identical acknowledgement from a restarted
receiver. Changing the message ID failed with -32602 for both pairs.
The signed sender verified and stored the recovered acknowledgements.
Both journals contain six completed executions, with 14 sender and four
receiver effect receipts. The sender database passed integrity_check
with two receipts and zero pending deliveries. Acknowledgement SHA-256

* DOCX f3c89a68df6e2c1622cb1900ff2186c46ef14d73b4b981187aea6ed4914bb12c
* PMD 77a43fca62501a17cf80052858011277e799611838b3d8c6d3156a6bc3b0fecd

The WASI P3 verifier digest was
72e6e50ac6fc59589319b176d5b6f540dc768281c9011733e548926231f4bae9.
Rust 1.97.0 full CLI tests initially passed 23 with three loopback
permission failures. All 26 passed with sockets available in 0.40 s.

The delivery client uses a stopped test snapshot and public assignments,
and transports detached proofs. The test provides no independent firm
enrolment or autonomous live delivery. Production trust review, complete
signed package installation, old-session migration and the outstanding
full-sale gates in PR-RD-14 remain open. Retain the compatibility launcher
until that migration and full browser journey pass.

### Live gateway delivery follow-up, 18 December 2026

The earlier stopped-session sender was replaced by a signed receipt_delivery
deployment inside the five-role review gateway. The local receiver now
generates its key before workspace creation and supplies only its public
key to the issuer. The test operator transfers the public assignments
to the receiver. The delegate invokes the signed pair and acknowledgement
operations over loopback HTTP. They use the same SQL provider and execution
journal as the browser approvals. The obsolete snapshot fixture and its
second sender deployment have been removed. There is no SQL polling.

The local factory and gateway ran with the component digests above, Node
24.18.0 and the previously built development CLI. The first authenticated
entry took 141,679 ms. The five browser roles, two imports, four detached
proofs and 15 axe scans passed. Against the previous clean signing run,
21 of 25 screenshots matched byte-for-byte. Four receipt fingerprints
differed with fresh keys. See the commands in the delivery procedure.
The house-delivery-access.mjs test confirmed 18 HTTP 403 responses on
the running gateway, covering both directions of privilege separation.

The first launch copied the delegate invitation to the participant
credential folder. Before transmission the test credential was moved to
the private client directory and the exported copy withdrawn. A second
native factory materialisation verified the corrected recipe creates
exactly five participant invitations and a separate delivery credential.
That second workspace was provisioned without repeating the browser
journey. The permission checks ran separately and also in the original
transport test. The final test source moves them exclusively into the
access test so the transport no longer reads any participant invitation.
The refactored client was syntax checked without resending completed
deliveries.

The running sender recorded both recovered acknowledgements. The gateway
journal closed with 90 completed executions and 122 effect receipts. The
receiver recorded six completed A2A executions and four effect receipts.
The two journals and business database passed integrity checks. There
were two delivery receipts and zero pending pairs. Receipt digests

* DOCX f93373cfb3a403a5e12a8d48d29deb6f8421dc5479b2cd4226cec3bd5409b463
* PMD bb15fc8b5837b79c6afc372d614e5aa8c7b462a4fb8c5df779d576c0c3ca5c34

This closes the live-store transfer test only. Automatic dispatch from
a durable event, independent organisation onboarding, the complete
single-command sale, migration and approval gates remain outstanding.
The local operator still supplies identities and public assignments.
The receiver stores detached proofs rather than the source contracts.

### Automatic delivery from a committed countersignature

Base a8d35a70f390378738659480b5a2c2909a4fe82b597c09674b1a4a80009553d6
plus local changes. See [qualification procedure](../../examples/house-buying/signing/delivery/README.md).
The signed document_signing 0.3.0 flow calls the pending pair query,
a private transport provider and the conditional delivery receipt writer.
It requires both a new countersignature and explicit task enrolment.
The participant UI, gateway executable and delivery WASM were unchanged
for this run. A macOS test observer started the receiving CLI, waited for
its listener and clicked the normal confirmation button in Chromium.
It made no outbound delivery request. The sender's transport key never
went to the receiver. The synthetic receiver was pre-enrolled for the
same resource and ran once per incoming request.

* Compiler build of signing/application.json used the same scoped records
  registry with the additional flow invocations and SQL and dispatch
  grants declared in countersign_revision. The signing WASM SHA-256 was
  593fa36e73699b8baa2ab70bdbbc1e04ee16e276cad2eeb09b31658d08ab89d2.
  The provider WASM in the running sender and receiver was
  99b86c023eca2ada4cf6f4a03da543ff4d05e2ecf39a38156415735d101f01fd.
* First entry took 145,288 ms. All five roles entered. The 18 negative
  access checks passed. The browser verified the DOCX acknowledgement.
  During PMD signing the gateway returned 429 and 422 and left an
  execution-store lock after commit. Both databases passed integrity
  checks. There were 70 completed executions, 93 effect receipts, no
  unfinished work and three detached signatures. Stopped the service,
  preserved that state directory and restarted with a clean copy of the
  verified database. First entry took 111,958 ms. The browser verified
  the three existing signatures before continuing. The second firm's
  PMD countersignature reached the receiver but confirmation timed out
  with HTTP 422 on the transitions and conversation reads.
* Final stopped journal verification found 79 completed executions,
  113 effect receipts including two send_pair and two delivery_record
  receipts, zero unfinished effects, four signatures, two committed
  acknowledgements and no pending deliveries. The receiving journal had
  two completed A2A requests and two receive receipts. All three SQLite
  integrity checks passed. Independent Node verification against the
  original public assignments, enrolled receiver key, stored proofs and
  inbox confirmed both signatures and each countersignature and matched
  both acknowledgement hashes. No repeat transfer was attempted.
* DOCX fde60950c5f40db8e336a0483e8284379ee6c07c9fe54a3ea0bbfd12f77e7c6a
* PMD 8e70df9d0998b7ad168dc3cb3628886f0a26149e95d26f0ed5e8ee347f06e09e
* There were 23 screenshots and 15 axe scans with zero findings. The
  two PMD receipt screenshots are missing. The browser journey did not
  pass uninterrupted. Human design acceptance is outstanding.
* The signing SQL checks, two native provider tests (including unrelated
  invoice proofs), WASI P3 build and strict Clippy passed. Native all-target
  Clippy initially reported unused guest code in the empty native binary.
  After conditional compilation the native checks passed and the rebuilt
  provider digest was 3eb2ff364a26a6ee646f24dce64a174222c8d9e2580dac2485.
  The final build and receiver fixture expiry tightening still need a
  full browser rerun. Rebuild from the pinned release inputs before
  attempting deployment.

### Remaining journal issue and build interruption

The original gateway detached the HTTP handler, but its later journal
stream polls could still be dropped inside a provider read on stream
closure or expiry. The follow-up change retains the permit through a
bounded host read. This is a candidate fix. The cause of each previous
lock has not been conclusively identified. The browser test now offers
TEST_JOURNAL_DISCONNECT=1 to interrupt an independent stream during
the waiting step. The new test is syntax checked only.

The updated CLI passed cargo check --offline --locked -j1 --bin fastgentic
in 257 s and cargo clippy --locked --offline -j1 --bin fastgentic --
-D warnings in 24.58 s. Native boundary checks and Gitleaks 8.30.1
passed (3,129 files and zero findings). The subsequent full CLI build
was stopped for disk exhaustion. The interrupt threshold fired and
compilation continued until terminated. Free disk reached 117 MiB.
Temporary Rust dependency and build caches were cleared, preserving
the last working binary and evidence. The new gateway still needs a
complete build and browser run with adequate free storage. Do not
repeat the completed deliveries to perform that test. Start fresh.

## 19 December 2026 — one fresh session from review to registration

Local uncommitted changes on redesign/rd-10-parity based on
a8d35a70f390378738659480b5a2c2909a4fe82b597c09674b1a4a80009553d6.
No push or external deployment. The earlier disk-limited build and PMD
disconnect were followed up using a new empty synthetic session. No
earlier deliveries were resubmitted.

The native CLI built in 188 s with cargo build --offline --locked -j3
--bin fastgentic, debug symbols and incremental compilation off. The
first authorised entry took 155,764 ms. This cold startup remains slow.
Node 24.18.0, Chromium headless shell build 1255, macOS arm64.
The scoped flow and record extension registry was used with
fastgentic-compiler build examples/house-buying/clearance/application.json.
The compiled components were signed by the fresh development factory.

| Local file | SHA-256 |
| --- | --- |
| CLI | 39a0e131a1621d41c2a122667083ba5ecced9133c567f6d27c98743b0dab96df |
| Shared app.js | 7d7ed10a38aaa1a1a164ae75778ecdcf9b1fcca82747c691b02ba94d5e70050e |
| Portfolio | c0794ad59732b19cf9deb33d2b1ccbda06a7a7a2418c8147144e658f400bda95 |
| Clearance | f79e8f215ac9a3df2f84577d117ed6df6a538db41b5f74717c63a74079ddc2b5 |
| Signing | 593fa36e73699b8baa2ab70bdbbc1e04ee16e276cad2eeb09b31658d08ab89d2 |
| Delivery | 71d2f5ac408ca46d7caa568f4cae82427742e52fe2c2a0cd3f9f9eee4820463f |
| Attestation | 3eb2ff364a26a6ee646f24dce64a174222c8d0a1db96c2ebc8d9e2580dac2485 |

Follow the [local procedure](../../examples/house-buying/signing/delivery/README.md)
with TEST_JOURNAL_DISCONNECT=1. This test used browser port 61201 and
receiver port 61203. The factory created five invitations and a separate
delegate. The test fixture then provisioned assignments, synthetic
instructions, a price, incompatible date windows and balanced settlement
before HTTP startup. No subsequent test SQL supplied a decision, legal
clearance, delivery, mandate or completion event.

| Acceptance area | Observed result | Remaining scope |
| --- | --- | --- |
| Browser recovery | house-signing.mjs reconnected an independent observer during each of four journal reads before confirmation. Both final receipt screens appeared. | This tests stream loss. Restarting a process mid-decision in this integrated session is separate. |
| Integrated sale | Same session, 30 matters, five browser identities, upload and compare both formats through simulated registration. | Begins at an accepted offer. Revised offers, funding, gifts and legal inference still require integration here. |
| Independent delivery | Four verifiable detached signatures and two signed receipts matched the receiver inbox. The gateway refused 58 unauthorised calls. | Local test enrolment and single-request receiver hosts. Independent firm administration and unknown delivery reconciliation remain. |
| Legal workflow | Nine authenticated decisions including a fixed evidence response and review, both clients approving £625,000 for 12 January 2027, exchange, simulated funds, completion, keys and simulated registration. Case notices updated. | No general enquiry editor, multiple date options, external notification delivery or real financial authority. |
| Fresh launch | Native factory and gateway started from new assets with empty reviewed-file staging. | Separate fixture preparation and receiver setup still prevent one-command launch. |
| Retirement | No legacy portal or worker ran in this test. | The RD-14 owner retains the full package for existing sessions until migration, parity, design acceptance and release qualification. No legacy production source deleted here. |

After shutdown both SQLite integrity checks returned ok. The read-only
house-sale-audit.mjs verified 196 completed executions, 257 receipted
effects, no pending pair, no remaining sale tasks and matching proof
references for every decision. The browser captured 35 screenshots and
24 axe checks found no violations under the selected WCAG 2.0/2.1 A/AA
tags. Automated screenshot comparison and human design review are pending.
The signing parties see private comparison files. Buyer and seller consent
shows the terms without publishing those private files to their libraries.

The clearance and signing check.mjs tests and six portfolio checks passed.
The SQL unit check alone uses dummy receipts. SDK npm test passed 68/68.
rustfmt --edition 2024 --check src/operations/sdk_server.rs, git diff --check,
scripts/check-native-boundary.py and scripts/audit-source.py passed.
No full workspace Rust suite or installed distribution test ran here.

The new workflow uses the existing signed JSON flow, record capabilities
and unchanged shared workspace code. Adding the clearance data model
also requires SQL schema and statement installation plus route grants.
It is not a JSON-only hot upgrade. This run adds no native domain route,
custom React view or second application server. The generic gateway and
catalogue are shared by other apps. The domain policy and settlement
tables remain house-specific. Cold start, multi-step setup and retained
legacy code still prevent an operational simplification claim.

## 19 December 2026 — renegotiation and waiting-task restart

Same local base a8d35a70f390378738659480b5a2c2909a4fe82b597c09674b1a4a80009553d6
on redesign/rd-10-parity. The native CLI, release component bytes and
shared app.js match the preceding run. The workspace JSON and access
profile now expose the existing price_review capability to buyer and
seller. The build-time case task limit went from ten to twelve for
eleven configured bindings. The browser JavaScript SHA-256 remained
7d7ed10a38aaa1a1a164ae75778ecdcf9b1fcca82747c691b02ba94d5e70050e.
No new runtime route implementation or case-specific UI code was added.

The [test procedure](../../examples/house-buying/signing/delivery/README.md)
used ports 61221 and 61223. The factory installed a new synthetic seed
with offer revision 1 accepted at £635,000, revision 2 proposed at £625,000,
and two revision 2 signing tasks. Assignment expiry is now a shared
deadline 3,500 seconds from fixture preparation. The signing keys and
invitations are still generated by the native factory. This eliminates
the test's post-install database writes. It does not make the short-lived
fixture a distributable release. The receiver still needs a separate
enrolment and a test host at delivery time.

* house-session-assignments.mjs opened the new store read-only. Initially
  its check counted the entire portfolio as one sale. The corrected check
  verified 29 unrelated active matters and zero signing tasks on CASE-01.
* house-offer-gates.mjs used a disposable copy of the seed. Rejection
  retained the original offer. Wrong tenant, role, stale price, revoked
  participant, replay, a single approval and a payment hold failed closed.
* The first entry exceeded the browser tool's 285 second timeout. A new
  read completed in 497 ms. Chromium opened a buyer decision. After a
  controlled gateway stop, house-offer-boundary.mjs verified the waiting
  execution at revision 6. Restart returned 503 after 216,565 ms and the
  second read succeeded at 217,557 ms overall. This is a cold-start issue.
* house-offer-restart.mjs checked the changed process ID and recovered
  the exact execution, digest and revision using the buyer's SDK client.
  The seller accepted in a separate Chromium context. The test did not
  demonstrate automatic recovery of an open browser tab.
* The access test first received 429 after creating one token per call.
  Using one session per role with logout retained the gateway limits
  and all 62 forbidden calls returned 403.
* With TEST_JOURNAL_DISCONNECT=1 all four independent stream observers
  reconnected before signature decisions. After the DOCX delivery, opening
  the PMD author task returned 422 once. The gateway did not identify the
  cause. With traffic stopped both integrity checks passed. Both uploads
  were present, only DOCX had proofs and a receipt, the PMD author was
  eligible and no execution or effect was pending. After reconciliation
  house-signing.mjs resume verified the original DOCX pair and receipt,
  skipped both uploads and completed PMD approval and countersignature.
  Both receiver acknowledgements verified. This was an assisted recovery.

The four local signing, clearance, settlement and offer checks passed.
Node 24.18.0 SDK npm test passed 68/68. Native boundary checks passed
and Gitleaks 8.30.1 reported zero findings across 3,144 files.
No full Rust suite, distribution installation or external deployment.

After receipt verification, house-clearance.mjs continued the same
session to simulated registration. With the gateway stopped, both
SQLite integrity checks returned ok. The original buyer decision was
completed at execution revision 13. The read-only sale audit verified
both price decisions, one price change, four signatures, two deliveries
and all nine downstream decisions for offer revision 2. All 223 executions
completed, all 290 effects had receipts and no pending delivery remained.
There were 37 screenshots and no violations in 24 selected axe audits.
The two price screenshots were not separately axe-tested.

The release blocker is the difference between test and installed
execution. The current native demo service variants support workspace
factory, HTTP and models. They cannot supervise the independently
enrolled A2A receiver used here. The browser observer currently starts
one receiver host per request. A generic receiver lifecycle with durable
enrolment, restart and unknown-outcome handling must replace that test
dependency. An application-specific relay would violate the platform
boundary. The RD-14 owner retains the legacy package for existing
sessions, private funding and research parity until integrated migration,
visual regression and human review pass. No legacy files were deleted.

## 19 December 2026 — supervised protocol worker and portal retirement

Local changes based on a8d35a70f390378738659480b5a2c2909a4fe82b597c09674b1a4a80009553d6.
See [the proposed supervision boundary](../adr/0048-supervised-protocol-receiver.md).
The supervisor dispatches the configured adapter using its signed contract
and existing execution store. It never forwards HTTP, parses a contract
or interprets an approval. The signing observer no longer launches a
host, polls lsof or sends a request. A separate one-shot delegated
reconciliation test still exercises the previous adapter contract.

The original writable readiness mount failed with create failed
Incompatible. The kernel forbids such mounts for journalled applications.
The replacement uses no guest mount. A successful short initial
invocation follows a real bind. Subsequent invocations accept one request
or finish idle. The former single connection behaviour remains the
default when the optional supervision field is omitted.

Local builds used Cargo with --locked --offline. Build the CLI with
cargo build -j2 --bin fastgentic. Build the guest with scripts/cargo-v4.py
build --release --target wasm32-wasip3 -p fastgentic-local-infrastructure
--features protocol-adapters and the pinned P3 toolchain.

* Native CLI SHA-256 0862b79ec4606e7b7be26809c6cd17d85cb5faaa8b74edd4af62d0e690029ab2.
* Local infrastructure WASM SHA-256 5e7406de33d9a2e8e90b45359e988d42884158af958ed1e7e5fbc00b030b027e.
* cargo test --bin fastgentic operations::demo passed 15/15 with
  loopback permission. Three socket checks initially failed with
  PermissionDenied inside the sandbox. Rust formatting passed.
* An isolated independent test client submitted both fixture proof
  pairs from the completed revision 2 sale to a separately enrolled
  receiver. Two acknowledgements verified and both altered message
  IDs were refused. The stopped store passed integrity checks with
  nine completed executions, two effect receipts and two inbox entries.
* Invoice conformance used fresh synthetic keys and generated approval
  vectors. This tests reuse of the receiver rather than the invoice UI.
  An initial supervised bind encountered a lease conflict. Before
  restarting we checked the stopped store and empty inbox, zero effects
  and zero events. The failed admission remained Running. We did not
  retry it or alter the database. A new listener verified both invoices.
  After a further graceful stop and restart, identical submissions
  returned the original acknowledgements and byte-identical inbox files.
  Changed IDs failed both times. Final integrity passed with 11 completed
  executions, the original interrupted admission and four effect receipts.
  The transport identity has no cancellation scope. Recovery of abandoned
  admissions still requires an authorised operator procedure.
* The source portal now permits existing sessions and isolated, headless
  compatibility checks that exit on completion. Four interactive fresh
  start combinations were refused before directory creation. Two existing
  installed session manifests were found locally. Neither session was opened,
  changed or deleted. No claim of legacy migration or recovery qualification.

The legacy package is retained under RD-14. Explorer still builds its worker
from examples/house-buying/prepared/worker.mjs and public-smoke.py uses the
old House Buying deployment as Travel's concurrent isolation peer. Keep
these gates and old signed versions until the RD-14 owner verifies a shared
replacement, installation and migration. The new signed sale still requires
private funding, gifts, research and broader legal workflow parity. No
external publication, deployment or human design review took place.

### Integrated rerun with the independently supervised receiver

A new empty session used browser port 61341 and receiver port 61343.
The local qualification commands are in the
[delivery procedure](../../examples/house-buying/signing/delivery/README.md).
This run used the buyer and seller browser phases without an intervening
gateway restart. The receiver ran as a separate protocol-receiver service
throughout both signatures. It accepted the signed workflow's requests,
without the browser test launching a process or submitting the proofs.
Cold entry returned 503 at 234,974 ms and succeeded at 235,476 ms overall.

All five roles entered, 62 forbidden calls returned 403 and all four
journal observers reconnected. Both author signatures, both peer
signatures, both signed receiver acknowledgements and the remaining
decisions through simulated registration verified. No PMD retry in this
run. Both gateway databases and the receiver journal passed integrity
checks after shutdown. The sender had 208 completed executions and
275 effect receipts. The receiver had 43 completed executions, two
effect receipts and two inbox entries. Idle listener windows explain
why the receiver execution count exceeds the delivery count. Browser
evidence comprises 37 screenshots and 24 selected axe audits with no
violations. These do not constitute visual regression or human review.

Native CLI Clippy with -D warnings passed. SDK npm test passed 68/68.
The native boundary and WIT checks passed. Gitleaks 8.30.1 scanned
3,148 files with no findings. No GitHub push or deployment.

### 19 December 2026 — human design acceptance and release qualification

The owner approved the reviewed signed workspace screenshots for buyer,
seller, buyer conveyancer, estate agent, mobile DOCX light, mobile PMD
dark and registration. Automated visual regression remains separate.

[Release PR 76](https://github.com/profitgrowinginnovator/fastgentic/pull/76)
contains the candidate. At 9cf1d7e all 145 guest inventory entries matched
the committed files. The publisher's frozen engine comparison against
c03bbb1 differs in 20 files after its two allowed Windows exclusions.
Publication requires matching qualified engines and application payloads,
followed by fresh installation and migration checks. No frozen source
exception or engine digest was changed.

A pixel comparison of the 37 matching PNGs from the offer and receiver
rehearsals used Playwright's PNG decoder and compared all RGBA channels
without masking. Dimensions matched throughout. 33 pairs were identical,
including the first entries, mobile light/dark views and registration.
Inspection of the four differing pairs showed new signed receipt digests.
DOCX author changed in rows 406–513 (digest wrapping moved the completion
label), DOCX peer and both PMD receipts changed in rows 406–438 only.
These captures predate the runtime dependency patch and do not qualify
a newly packaged build.

The initial GitHub audit required Wasmtime 51.0.2. After updating both
lockfiles, cargo audit passed for Cargo.lock and spikes/rig-p3/Cargo.lock
with 1,662 advisories loaded. The workspace retained non-fatal chrono and
serde-family warnings. The P3 native boundary check passed with the same
170 kernel and 171 host packages and matching WIT copies. The SDK suite
passed 68/68 after strengthening the signed presentation escaping test.

### 0.4.0 main retry and resident workforce repair

[Run 50525763185](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50525763185)
tested 2e21750faab963d23d6784b1c51fec6c3f9147380e46fde5f0c32e7356fff298.
All six installed builds, the production fixture, Linux packaging, demo build
and four other demo journeys succeeded. The house-buying browser timed out
waiting for the gift review claim after upload. Publication was skipped.

A fresh local copy reproduced HTTP 422 on the inbox list with one unclaimed
offer in the synthetic workforce store. Loading a second host on the same
deployment failed with exclusive resource unavailable. The repair in
689b91350bf39c2e24fb5a3577915b3dd0f3bb8ee7ae58b7b5cdc87e21444840
uses the resident workspace provider. An offline debug CLI build with the
original package assets and a fresh factory session reached the real
browser list, claim and seller exclusion assertions. The workforce record
had one assigned offer at revision 1. Seven host library tests, four SDK
server tests and four security boundary tests passed locally, as did
formatting, Clippy for the host and CLI, and the constitution check.

The subsequent intake assertion failed. Two client instruction downloads
produced zero participant rows. A separate read of assigned_case through
the packaged host also encountered exclusive resource unavailable while
the sale gateway was open. The legacy carrier still starts a second host.
Keep the signed instruction, independent enquiry delivery, full browser
journey, production and publication gates. No release acceptance is
claimed for this diagnostic run.

The same assigned_case read completed after stopping the test gateway.
[Engine run 50531318590](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50531318590)
built the literal repair revision on all six native runners. The twelve
downloaded file hashes matched the generated inventory. All six hosts
changed. The two Windows compiler binaries also changed. The four Unix
compiler hashes remained identical. These are candidate pins for review.
