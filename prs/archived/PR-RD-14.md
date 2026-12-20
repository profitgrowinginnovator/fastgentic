# PR-RD-14: House buying declarative flagship and independent organisations

**Status:** In progress. **Dependencies:** RD-5, RD-9, RD-10, RD-11.

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

examples/house-buying incl portal, coordinator, legal, knowledge, funding, seller, federation, native conveyancing worker.

## Implementation

Model reusable JSON capabilities and role/resource policies for buyer, seller, buyer/seller conveyancers and estate agent; independent organisations have scoped records, signatures and delegated A2A handoffs. Use a single logical gateway and one universal webchat, role-based synthetic sign-in for demo only, independent browser contexts. Preserve accepted offer, renegotiation, funding/gift, DOCX tracked revisions, permissioned legal RAG, independent review and countersignature, missing evidence enquiries, conflicting dates, fraud hold, exchange authority, completion, keys and simulated registration. Use generic document editor/comparison, signing review, offer table, finance chart, timeline, evidence/citations, approval inbox, notifications. Cross-firm messaging via durable generic events/outbox and A2A, not polling business/execution SQLite. Convert generated definitions/SQL glue to declarative records/migrations; keep true domain SQL only if supported declarative record extension is documented and reusable. Preserve actual inference and explicit synthetic boundaries; no money or real title transfer. Reuse human-work engine and versioned artifact refs. Remove bespoke `portal/app.jsx`, role-specific JSX/CSS, handoff scripts, native domain website, per-role commands/gateway launchers after equivalent tests. Keep browser scenario tests under test tooling, not app runtime.

## Mandatory acceptance

Fresh launch one command, one shared webchat bundle across house-buying perspectives, five independently authenticated perspectives and all listed legal/funding/completion gates. Real signed DOCX review, digest-bound signatures, independent approval, real local inference/RAG where claimed, signed A2A delivery, stale approval invalidation, restart during waiting task, replay and fraud hold. Full transaction not falsely called a short tour. Demonstrate JSON-only adding approval and UI component with v1 waiting and v2 running. Visual review of buyer, conveyancer, seller, estate agent and mobile; no raw token copying, domain JSX/JS runtime or per-role process requirements. Delete redundant paths only after tests.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.

## Prototype-to-release implementation

The coordinator's case-status execution carries a signed catalogue view.
Its case reference and stage bind to the execution's system-of-record
output. The view uses the existing coordinator execution scope and
introduces no new public route or action authority.

The professional portfolio source is in `examples/house-buying/portfolio`.
Its list and detail queries share the coordinator system of record and
apply actor and tenant membership before keyset pagination or direct
case lookup. The shared workspace embed opens a signed detail execution
as a conversation. The proposed principal binding is documented in
[ADR 0041](https://github.com/profitgrowinginnovator/fastgentic/blob/f6a8b2544b6c4115924e12a903306bfb0161dd1a461eec2c8b56d2cec780b714/docs/adr/0041-principal-bindings-for-record-reads.md).

Document access and action redemption still need the same membership
checks. Task completion must use signed action references, with stale
revisions rejected by the gateway.

### Chat-first review direction

Use the shared Fastgentic webchat as the primary interface for each
perspective. Show the matter list, case details, evidence and approvals
as catalogue views in a conversation. Attachments start in the shared
composer. Use the gateway's current action offers for mutations.

The generic embed must support a compatible application redeploy using
the same frontend bundle. Qualify a JSON-only change to a case response
and a workflow action under a new signed digest, then verify that an
existing conversation remains pinned to its original digest. The
local chat-first design preview exercised
the same webchat with home sales, invoice and service desk fixtures.

### Portable Markdown evaluation

The chat-first prototype compiles its authored Markdown contract and
title register to validated PMD and derives PDF and print-layout HTML
from those PMD bytes. Evaluate PMD as the canonical artifact for newly
authored documents. For revision and signing acceptance, compare the
document body between revisions, retain the full immutable PMD and
rendered digests, and bind signatures to the exact reviewed revision.
This preview does not qualify a change to the signed DOCX review contract
or conversion of existing signed artifacts.


The local signed workspace delivers published PMD pages and format
downloads through an authenticated, content-addressed gateway read.
See [ADR 0042](https://github.com/profitgrowinginnovator/fastgentic/blob/f6a8b2544b6c4115924e12a903306bfb0161dd1a461eec2c8b56d2cec780b714/docs/adr/0042-authorized-artifact-delivery.md).
The shared composer offers an upload when the signed detail result exposes
an open request for the authenticated principal. The gateway validates
the PMD and records the submission through the signed application.
Assigned reviewers can record review of the current document digest
through a signed action. [Local qualification](../../docs/evidence/PR-RD-14.md)
records the tested paths and remaining acceptance gates.

### Current acceptance status

The [local evidence](../../docs/evidence/PR-RD-14.md) now covers recovery
after a renderer crash before receipt journalling, a compatible JSON-only
approval upgrade with a waiting review, and an uninterrupted browser
sale from revised-price consent through simulated registration. The sale
uses separate buyer funding records and synthetic upstream inputs.
A second sale rejected exchange after a new alert.

The signed research workflow now answers questions using two pinned
records and live local inference. Buyer and seller firm isolation,
revocation and webchat follow-ups passed on a separate synthetic matter
profile. The draft carries no legal authority. See [the handoff design
proposal](https://github.com/profitgrowinginnovator/fastgentic/blob/f6a8b2544b6c4115924e12a903306bfb0161dd1a461eec2c8b56d2cec780b714/docs/adr/0047-independent-approval-delivery.md).

The native workspace factory now provisions the five-perspective
review slice with fresh invitations, journals and signing keys.
The test seeds synthetic assignments after provisioning. Both DOCX and
PMD passed browser import from empty staging, download, comparison,
reopening and countersigning. A separate session resumed after manual
journal recovery. See the [review and delivery procedure](https://github.com/profitgrowinginnovator/fastgentic/blob/f6a8b2544b6c4115924e12a903306bfb0161dd1a461eec2c8b56d2cec780b714/examples/house-buying/signing/delivery/README.md). The signed receipt workflow passed
A2A transfer to a separate local receiver, duplicate delivery after
restart, changed message ID rejection and sender acknowledgement
recording. For opted-in assignments the signed countersignature workflow now
sends both proofs directly through the scoped WASI provider. Both DOCX
and PMD acknowledgements were verified in the live store. A delegated
client remains for separate recovery tests. The standalone design prototype is retired.

The 19 December fresh run recovered all four deliberate stream disconnects
and completed both formats through signed A2A acknowledgement. The same
session continued through a fixed evidence enquiry, approval, dual consent
to a replacement date, exchange, simulated funds confirmation, completion,
key release and simulated registration. The independent audit verified
both deliveries, four signatures, nine decisions and all 257 effect receipts.

The next installation included the signing assignments in the seed.
The signed buyer price decision survived a gateway restart. Buyer and
seller accepted £625,000 against the original £635,000. Both firms
signed revision 2 and the same session reached simulated registration.
The independent audit verified 223 completed executions and 290 effect
receipts. Opening the PMD author decision required assisted recovery
after a 422. Cold start exceeded the first read timeout.

The native protocol-receiver now supervises the signed adapter independently.
A new browser run completed both formats and registered the simulated sale
without per-request host startup. The gateway recorded 208 completed
executions and 275 receipted effects. The receiver recorded 43 completed
executions and two receipts. A separate invoice test verified recovery
of the same acknowledgements across a receiver restart.

New interactive source portal sessions are retired. Keep the legacy
worker and compatibility tests under RD-14 for the two retained sessions,
the Explorer dependency and the Travel isolation gate. Do not remove old
installations or reset their stores. The RD-14 owner can delete the legacy
package after migration, release qualification and feature parity.

RD-14 remains open. The [clearance application](https://github.com/profitgrowinginnovator/fastgentic/blob/f6a8b2544b6c4115924e12a903306bfb0161dd1a461eec2c8b56d2cec780b714/examples/house-buying/clearance/README.md)
still relies on synthetic settlement, a fixed enquiry and one replacement
date. Integrate funding, gifts, permissioned research, broader enquiry and
date handling and notifications. Package the two supervised services with
independent enrolment and no test setup. Address the receiver lease conflict,
idle journal growth, rebind gaps, earlier HTTP 422 and cold-start delays.
Complete visual regression and human approval. See the
[service proposal](https://github.com/profitgrowinginnovator/fastgentic/blob/f6a8b2544b6c4115924e12a903306bfb0161dd1a461eec2c8b56d2cec780b714/docs/adr/0048-supervised-protocol-receiver.md)
and [qualification evidence](../../docs/evidence/PR-RD-14.md).
