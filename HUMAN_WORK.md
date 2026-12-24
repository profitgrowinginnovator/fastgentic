# Human work reference design

Human work is a capability implementation, not a sixth abstraction or a special kernel state machine. It accepts typed work input and returns typed deliverables; it may suspend, delegate, revise and request peer review. Human and AI can invoke each other through child executions with bounded delegation and explicit permissions.

## Contract review example
Input: case ID, pinned contract artifact version, AI findings, relevant policies and deadline. Assignment constraints: verified skills, jurisdiction, firm authorization, conflict clearance, capacity and separation of duties. Provider selects eligible workers or offers self-claim; claim is atomic, reassignment revokes old access. Task state: created/offered/claimed/in-progress/submitted/under-review/revision-requested/completed; alternate decline, escalation, cancellation and expiry. Store drafts and progress durably. Human task lifecycle maps onto generic waiting/runnable/completed states. No guest stays alive for days.

Output: reviewed version, genuinely redlined DOCX artifact, structured findings, outstanding enquiries, reviewer attestation bound to document digest and authenticated identity. Technical validation checks schema, required artifacts and version; professional quality requires authorized reviewer. AI cannot attest as human. Reauthorize on open, action, delegation, submit and resume. Reject stale documents, stale claims and unauthorized submissions. Maintain document lineage and audit history.

Workspace: JSON-render case panel, findings, document comparison, research actions, delegation and submission. Integrate real document editor (e.g. Word or ONLYOFFICE) rather than implement OOXML editing engine. Validate tracked changes in actual DOCX, not just colored text. Use secure external workspace if MCP Apps client cannot host editor. No assumption about named assistant support. External editor licensing and integration must be checked before selection. For tests use synthetic contracts only; not legal advice.

Workforce provider: directory, eligibility, assignment, claim, task updates, notifications, event emission; use existing storage, identity and queue providers. Local implementation can be one component. Collaboration provider handles editor integration. Human tasks can invoke AI research and deterministic checks under delegated grants. Agent can request human expertise but cannot bypass assignment or approval policy. Escalation and deadlines use generic durable timers. Optional commercial workforce/escrow capabilities remain outside core.

## Extensibility proof
Freeze host and compiler digests before adding human extension. Register manifest, compose workforce provider into infrastructure WASM, build new application. Existing application artifacts unchanged. Run end-to-end: AI analyzes synthetic contract -> qualified human claims -> host killed -> resume -> human delegates AI research -> real redlined DOCX -> peer review -> typed completion -> parent resumes. Negative cases: unauthorized worker, conflicting claim, stale document, revoked access, duplicate event, fake attestation, expired task. Replace workforce provider with compatible second implementation without rebuilding app. Record actual evidence and limitations.

## Authoring a shared queue

See the [sale](crates/compiler/tests/work/sale.json) and
[discount](crates/compiler/tests/work/discount.json) qualification definitions
and [decision record](docs/adr/0059-human-work.md). These examples are
integration fixtures. Each uses the same flow, workforce provider and inbox.

1. In a flow, declare typed facts, subject, document and effect fields.
   Set the work_item target, contract and result field. Define the queue,
   role, qualification, firm, jurisdiction, escalation role, deadlines,
   decision forms and quorum under policy version 1. Omit assign_to for
   open claims. Use display for guidance and labels. Explicitly branch on
   the approved choice and fail closed on other results.
2. Provision the audited-workforce provider with the
   [directory schema](components/providers/sqlite/workforce/schema.sql).
   The operator controls worker, qualification, worker_role and clearance.
   Only a trusted document service may update work_evidence. The current
   projection binds the SHA-256 of the exact UTF-8 review text. Preserve
   prior revisions. A digest of extracted text cannot stand in for the
   signed bytes of a DOCX or PMD file.
3. Grant the flow invoke:workforce, fs:workforce and
   workforce:start:&lt;policy-digest&gt; using the validated Policy::digest.
   Reviewers need fs:workforce and workforce:review:&lt;queue&gt;. Grant
   workforce:delegate:&lt;queue&gt; separately. Restrict queue-specific
   cancel and revise grants to the requester where required. The signed
   test resolves these grants in its harness before compilation.
4. Configure the [shared workspace](sdk/embed/README.md) and run the
   durable scheduler. Do not trust a client-supplied actor, decision event
   or completion flag. On interrupted action, reload the inbox and inspect
   history before deciding whether a new submission is needed.

### Live clearance and evidence changes

An authorized directory operator can submit a `directory_change` through
the workforce review route. Follow the [exact grant and recovery
procedure](docs/adr/0073-work-directory.md). A revoke supplies `op` set to
`revoke`, `worker` and `subject`. For a replacement supply `op` set to
`supersede`, `subject`, `previous` (the current preview SHA-256), `title`
and `preview`. Keep this authority separate from reviewer accounts.
Refresh the inbox after a stale action. Only a new proposal may seek
approval against replacement evidence.
