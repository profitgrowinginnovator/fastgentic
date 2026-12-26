# Headless client

Construct a FastgenticClient with endpoint and getAccessToken. Optional fetch injects a transport. Each operation accepts an AbortSignal.

| Operation | Result |
| --- | --- |
| runAgent({threadId, runId, text}, signal) | Async iterator of validated AG-UI events. Premature EOF raises a disconnect error. |
| invoke({application, capability, input}, signal) | POSTs JSON to the registered public capability and returns an Execution. |
| resume(execution, signal) | Continues an authorised execution and checks that the response has the requested execution ID. |

Execution contains execution, status, revision, output_json, subscription and failure. The revision is a nonnegative safe integer. A waiting execution can name the event or child it awaits. Parse output_json when present. The client limits an invocation to 64 KiB of input and 256 KiB of response. Resolve an ambiguous transport failure before repeating a user action.

The [headless delegation example](../../sdk/tests/delegation.mjs) exercises waiting, child completion and parent resume.

The embedded fixture also exposes cancel(execution, revision, signal). It uses the authenticated caller's cancel scope and submits the observed revision to the durable store. The client validates the returned execution ID, terminal status and revision. The production single-principal Cloud Run ingress currently exposes invoke and resume only.

### Embedded reviewer profile

claimTask(task, revision), saveReviewDraft(task, revision, original, findings) and submitReview(task, revision, original, reviewed) return the new revision. The signed workforce provider checks reviewer assignment, qualifications, version and workflow state. downloadOriginal(task, revision, digest) returns bytes after SHA-256 verification. importReviewedDocument(task, bytes) returns the verified digest. The qualification fixture binds import authority to a separate editor identity, a case and the retained professional editor's change report. This profile currently supports documents up to 48,000 bytes per import. The server and SDK both check the digest.

Reproduce from the repository root after building the SDK and the PR-09 audited infrastructure with `python3 scripts/pr14/human-work.py`. The integration uses synthetic session tokens, two actual DOCX versions and the qualified frozen host.

listTasks() returns up to 32 currently eligible or assigned tasks under the caller's tenant, qualification, clearance, capacity and deadline. saveReviewDraft and submitReview accept an optional request ID following the AbortSignal parameter. Reuse the same ID when deliberately reconciling a missing reply. With the current workforce profile, the original successful receipt is returned only for an identical request by the still-authorised actor. A changed payload conflicts. The provider commits the receipt and state transition together.

### Reopening workforce reviews

Use `listTasks()` to get the current task revision. `claimTask(task, revision)` returns the new revision. With the original evidence SHA-256 and the current revision, `openReview(task, revision, original)` retrieves the phase and saved findings. `saveReviewDraft` persists the findings and advances the revision. Re-list after a competing update. On restart, authenticate again and reload the task from the service.

For an existing signed workspace, a local SDK gateway profile can bind the SDK’s `POST /workforce/review` endpoint with `"workforce_review": ["workforce", "workforce.claim@1", "workforce:list"]`. The entries select the installed infrastructure route, contract and required principal scope. The authenticated identity also needs `invoke:workforce`. The workforce component checks the operation grants, tenant, directory eligibility, task assignment and revision. Use one binding for the workforce directory so its exclusive filesystem grant has a single owner.

The browser review route accepts the tagged workforce commands `screen`, `list`, `act` and `directory_change` subject to the provider's grants. Use the screen's action reference for case controls. The gateway rejects service commands such as initialization, direct activation, advice reservations and reconciliation before dispatch. Existing untagged document review requests retain their original contract.

An assigned reviewer can request the mounted original with `downloadOriginal(task, revision, original, signal)`. The local audited profile supports an attested upload with `importReviewedDocument(task, bytes, signal, { revision, original })`. The signed provider checks the case-specific editor grant, source digest and task revision, then compares the uploaded revision to the editor's mounted attestation. The local profile bounds original and reviewed files at 6,000 bytes and the request body at 8 KiB. Existing clients can continue to use the three-argument import on their existing SDK backends.
