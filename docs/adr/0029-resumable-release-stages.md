# ADR 0029: preserve build and qualification identity across publisher repairs

Status: implementation in progress; not a claim that cache reuse is qualified yet.

The monolithic workflow loses successful build/model work when a later publisher
step fails. Compilation caches help, but they do not establish qualification. Split
public artifact construction, native website qualification and publication into
independently rerunnable stages. Keep build/test recipes in separate reusable
workflow files so editing the publication job does not silently change either
recipe's declared inputs. Final publication still requires the existing native,
CodeQL, signing, PostgreSQL/image and production-packaging gates.

Use three explicit Git input groups: full source snapshot, artifact build inputs
and qualification inputs. Build inputs include the dedicated build recipe and
runtime/dependency/builder sources; exclude only explicitly enumerated publisher
and qualification-only files. Qualification inputs include its dedicated recipe,
runner/assertions, browser drivers and dependencies, and actual tool identities.
Actual artifact bytes, manifest bytes and platform are always checked separately.
Changing fingerprint policy invalidates the corresponding identity. Prefer
conservative extra rebuilding to omitting an input. Never treat a cache hit as a
passed test.

Version-2 build provenance retains the original build commit, its original full
source hash, the relevant build hash and artifact inventory. A later publication
records its own commit/full source hash and that original build provenance. Do not
rewrite an old SOURCE-INPUTS stamp to pretend a cached artifact was rebuilt. Keep
version-1 signed publication/cache validation for existing installations and cases;
require complete additional provenance for version 2. Existing signed objects and
private cases are not migrated or deleted.

Qualification reuse requires an explicit successful receipt matching the actual
runtime/manifest/platform, qualification input hash and tool identities. Sign
reusable receipts with the existing release identity after the real journey has
passed and all owned processes are cleaned up. Verify signatures, complete fields,
resource bounds and expiry before reuse. Invalid/missing receipts require fresh
qualification; changed runtime/test inputs cannot inherit a pass. Publication
still performs fresh signed-publication and source-unavailable smoke checks.

Only public packages, public provenance and bounded receipts may be cached or
uploaded. Never include private factory sources, cases, homes, keys or tokens.
Compile signing tools before making credentials available. Save model/tool/build
work before unrelated later stages can fail, while verifying all restored digests.
Qualification can run independently per catalog journey and target. The six
native website target remains a real runtime/browser/model requirement, not a
cross-compilation claim.

Implement incrementally: input identity and tamper tests; versioned provenance
with legacy compatibility; signed receipt creation/verification on real journeys;
then reusable workflow boundaries and hosted repair/reuse tests. The existing
pipeline remains gated until the replacement's actual acceptance passes.

## Linux packaging repair replay

The final-main PostgreSQL/image fixture in run `49059584738` passed, then the
independent Linux scratch-image packaging job failed before tracing because it
called `target/debug/fastgentic-distribution` without building it. The packaging
job now compiles that native helper without release credentials and binds its
absolute path explicitly. No runtime or kernel change is involved.

A repair branch may dispatch the existing workflow with `packaging_from_run` and
`website_only=true` to exercise only packaging against a prior passed main
production fixture. Admission checks numeric run identity, repository, main push,
workflow path and the actual production-fixture conclusion before downloading
its immutable named artifacts. Replay has only contents/actions read permission,
no release environment, and cannot publish. The main stable path still requires
its own production fixture, same-run artifacts and packaging result.

```sh
gh workflow run publish-main.yml --ref REPAIR_BRANCH \
  -f packaging_from_run=QUALIFIED_MAIN_RUN_ID -f website_only=true
```

Inspect the actual job result; a successful artifact download or workflow
submission alone is not a packaging pass. Passed website build/journey caches
remain independently verified by their existing signed input fingerprints.
