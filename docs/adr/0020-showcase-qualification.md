# PR-20 qualification and incremental explorer

The source example runners referenced a missing `scripts/binstall/v0.1.0.json`.
Restore only the Apple Silicon host/compiler pins recorded in PR-19 and verified
against the two installed release inventories. Other platforms remain unqualified.
This is not a release download manifest. Do not infer trust from a newly computed
digest or remove the existing comparison.

Retain the existing workspace and loopback SDK gateways. Add read-only inspection
through the signed SQLite observer with explicit inspection permission. The
inspector is an adapter and presentation, not an execution engine. Its projection
must omit inputs, checkpoints, credentials and private receipts. Reuse the same
schema for unrelated examples. Existing databases and application definitions
remain intact; no migration is required for read-only metadata projections.

Qualification repairs: the cached RustSec database identifies three serde_json
1.0.154 advisories fixed by 1.0.157. Update only that locked package. Native
resolved-inventory comparison shows exactly one version change in each inventory,
so record that explicit patch in both dependency locks; retain direct allowlists.
Compatibility tests and the native boundary check must pass before qualification.
The existing PostgreSQL client implements fallible-iterator 0.2, while the root
manifest declared 0.3; pin the provider's direct trait dependency to 0.2.0.
Native test builds must not pass guest-only --export flags to Apple's linker;
guard those build-script flags by target architecture, preserving WASM outputs.
Frozen release binaries are used only for the prior qualified execution ABI;
patching Cargo.lock does not remediate their embedded dependencies or qualify a
new production release. Report their inventory separately from newly built code.

The serde_json patch removed an unchecked-number constructor used by jsonschema
0.64.1; native compiler compatibility failed with E0599. Upgrade the compiler's
schema library to cached 0.65.0, which validates without that constructor, with
network/file resolver features still disabled. Record the complete lockfile
change and rerun real compiler fixtures, canonical round trips and negative tests.

The new tenant observer permission applies only to graph/effect/event metadata.
It never authorises `observe` business output or `observe_child` output. Both the
signed max-grants and authenticated principal must permit it; the loopback
operator adapter uses a separate read-only deployment. Owner observation keeps
its prior semantics. Never grant this scope to customer sessions.

The checked-in kernel filesystem policy uses OS-held directory locks, whereas
the historical frozen release has different crash-recovery behaviour. Source
qualification therefore needs a separately recorded native pair after the
security patch. Examples may select an explicit `local-source-qualification`
manifest together with an explicit library directory. Both binary SHA-256 values
are still checked on every selection. The default historical release pins remain
unchanged. This local mechanism is not release signing, publication or production
qualification. Run compatibility/regressions before using the pair for final gates.

Unresponsive-worker qualification uses a separately signed `bounded-demo-sla`
profile with a wall-clock claim lease of at most 60 seconds. It does not advance
the OS clock or change overall task deadlines. The SLA schema is provisioned only
when creating a new disposable fixture; no existing or production database is
migrated. Claims and lease records commit together in the audited provider.
Expired claim access is checked from persisted state even if a caller omits the
new profile scopes. A separately authorised qualified supervisor expires the
claim and reassigns it after eligibility/capacity checks. The waiting execution,
original document binding and prior version/audit history remain intact. The
native kernel and compiler are unchanged by this workforce extension.

The first restart qualification found a missing import in the supervisor after
its child had already exited via SIGKILL. Only the orphaned credential file was
retained under a new name; business databases were untouched. The supervisor now
records the owned PID, application, listener port and token digest. It can remove
an orphan token only after verifying that ownership record, exact digest and OS
process absence. A live/reused PID is refused. Clean resumes retain the same
loopback origin so browser bookmarks remain scoped to their original workspace.

The operator portal exposes the existing fraud-hold capabilities to separately issued risk-officer and independent-verifier fixture identities. A fresh build initially exceeded the unchanged 64 KiB canonical-definition limit by adding redundant `protocols: []` metadata to browser-only exports. Browser exports now use the already accepted empty export object: they keep their exported names and advertise no protocol. The compiler/host limit and dependency boundary are unchanged. Failed new-session preparations are retained in qualification logs, never presented as completed journeys.

Cold preparation subprocesses now use the same owned process-group cleanup as serving. Interrupting preparation closes its disposable descendant group rather than leaving a native build/invocation orphan. New launcher fixture identities are bounded to a two-hour synthetic session (helper maximum four hours); ordinary examples retain their one-hour default and existing signed sessions are never silently renewed. This is not a change to production timer or trust semantics.

Manual serving now owns a bounded local carrier for already-authorised inter-firm facts. It starts only in manual/short-introduction mode, waits for an IPC readiness receipt, and invokes existing scoped senders and signed WASM receivers. It never makes a client or lawyer decision. Fixed source queries are read-only; receiving writes occur through the normal authenticated operations. Stable recipient idempotency keys permit at most three delivery attempts; unconfirmed outcomes remain explicit in a fsynced private audit. The carrier is limited to four hours, 128 attempts and a 120-second operation deadline with process-group termination. Full autoplay retains its independently qualified clients, avoiding duplicate listeners. This is local example orchestration, not a new kernel primitive or a public protocol gateway.
