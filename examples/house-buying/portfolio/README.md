# House buying matter portfolio

This signed application reads the coordinator's existing sale and milestone
records. It uses the shared paged-table and record-detail catalogue nodes.

Apply the `membership` migration to the coordinator database before enabling the
portfolio. Provision assignment rows from an authorised operator or
assignment workflow using the tenant and actor IDs from authentication.
Existing sales acquire no assignments automatically. The signed statements
filter membership before resolving case details or applying the page limit.

Install the two statements through the existing SQL provider. The list
capability accepts a keyset cursor and returns up to 25 assigned matters.
The detail capability accepts a case reference. Both derive tenant and actor
from invocation context. The gateway deployment must grant the matching
invoke and SQL scopes to each intended participant. This application
does not grant assignment rights or change case state.

## Open in the shared webchat

Use a gateway build that implements `/presentation` and the execution
journal endpoint. The installed demo runtime predates those endpoints,
including the installed binary labelled 0.3.1. The deployment also needs
an execution-store component with conversation and execution journal
support.

```sh
npm run build --prefix sdk
node sdk/embed/build-workspace.mjs examples/house-buying/portfolio/workspace.json target/matter-workspace
fastgentic sdk serve /path/to/prepared-profile \
  --web-assets target/matter-workspace \
  --token-file /path/to/private/operator-token \
  --principal-digests /path/to/private/principal-digests.json
```

The workspace profile uses the established `workspace_deployment` mode.
Bind the aliases `matter_portfolio.list` and `matter_portfolio.detail`
to the corresponding signed routes. Grant `conversation:detail` to
participant identities that may refresh a matter in its chat. The default
gateway identity can remain unprivileged. The browser receives a
participant invitation, exchanges it for a scoped session, and does
not persist the invitation. Package fresh compatible releases with the
same route aliases to keep the browser bundle unchanged.

A buyer or seller can open a single property. Professional users can choose from up to 25 assigned records per page. On the overview, **Your actions** shows the signed tasks available to that participant. **Refresh case** checks for the other party’s response. Opening a task keeps the comparison and confirmation steps separate. [Follow one sale in five roles](../../../docs/demos/webchat.md#one-property-five-people).

## Published document revisions

Apply the `documents` migration and the `document-assets` migration after the `membership` migration
with SQLite foreign keys enabled. Provision only validated PMD revisions. The publishing operator
retains each complete PMD externally by SHA-256 and records its reference
and bounded body text in `matter_document`. Share a revision by granting
it to a specific tenant, actor and case assignment in
`matter_document_grant`. Nothing is granted by default.

Configure the public aliases `matter_portfolio.documents` and
`matter_portfolio.document` for the signed routes. Grant their matching
invoke and SQL permissions to eligible participants and bind the two
statements in the existing provider. Grant `conversation:document` if
the participant may refresh a document in its conversation. Separate
membership and per-revision grants protect list and direct read. The
document list pages eight revisions at a time.

The current release previews rendered PMD pages and offers PMD, PDF and
printable HTML downloads. Store the verified publish outputs as files
named by their SHA-256 digest. Record each asset's exact format, page,
digest and byte count in `matter_document_asset`. PMD, PDF and HTML use
page zero. Rendered pages use consecutive numbers beginning at one.
The legacy document body column is retained for previous releases. The
current case document execution returns only revision metadata.

Bind the internal `document_asset` route to the SDK gateway profile.
Give eligible identities the matching invoke and SQL statement grants.
The publication directory is relative to the private deployment
profile.

```json
{
  "artifact_read": {
    "directory": "publications",
    "route": ["document_asset", "matter_portfolio.document_asset@1"]
  }
}
```

Each preview page and download checks the current case and revision
grants. Removal of a grant blocks subsequent transfers. Older
execution histories may retain bodies returned before this change.
Uploads and signing remain separate workflow acceptance gates.

Run the focused migration and query checks with Node 24.

```sh
node examples/house-buying/portfolio/documents-check.mjs
```

## Live design

The shared workspace opens the first assigned case and keeps the paged
matter queue alongside the conversation. On compact screens the queue
opens from **Browse matters**. The theme icon controls both the portal
and webchat. The signed case view uses the shared JSON-render
`ProcessTimeline` component. Its milestone labels and active step
come from the signed detail capability's coordinator record projection.
There is no frontend stage mapping.

## Buyer and seller entry

Apply the `workspace-entry` migration after the `membership` migration, with foreign keys
enabled, before activating the current portfolio release. Provision a
single-case entry by linking an existing assignment to a buyer or seller
perspective. The entry controls the opening layout. The assignment and
document grants still control data access.

Expose `matter_portfolio.entry` through the existing gateway with its
matching invoke and SQL grants. Buyers and sellers can use the single-case
workspace with no portfolio-list grant. The visible next step is derived
in the signed detail capability from the coordinator sale stage and the
party's recorded instruction. Professionals without a single-case entry
continue to open the assigned-matter queue.

Run `node examples/house-buying/portfolio/workspace-entry-check.mjs` to
verify the entry and case-read rules against the SQLite schema.

## Document review receipts

Apply the `document-reviews` migration after the document membership and asset
migrations. Provision a task in `matter_document_review` for the owner
of an active revision grant. The signed document result exposes task
availability. Both workspaces use `documents.document.taskPlacement` set to
`"case"`. The shared workspace lists reviews and approvals for the signed-in
participant in **Your actions** below the case summary. Choose **Review
document** to start the signed flow for that exact revision. The document
viewer only opens evidence. Returning to the case refreshes the offers.

The placement requires an after-summary action section and configured
document tasks. Each page reuses the authorised document list and checks
metadata for at most eight revisions. No file, model or decision is requested
by those checks. Use **Next actions** for later pages. Failed checks show
a retry notice. Omitting the placement retains document-level controls for
older configurations.

Expose only `matter_portfolio.review` for this workflow. Bind the two
internal review capabilities and their named SQL statements through the
existing provider. The reviewer needs the review invoke scope, its
required nested call scopes and `deliver:ack_document_review`. Keep the
private open and write routes out of the public gateway aliases.

The signed action records review of the current exact publication.
A superseding revision or a revoked grant prevents the write. This
receipt has no signature or exchange authority.

## Document submissions

Apply the `document-submissions` migration after the `membership` migration and before
activating the signed portfolio with the submission output. Link an open
request to an existing matter assignment. The signed detail capability
returns the first open request without a recorded submission for that
principal. Choose a PMD in **Your actions** and select **Upload document**. The SDK compares the receipt to the digest and size of the
selected bytes.

Configure the local SDK profile through
[ADR 0044](../../../docs/adr/0044-authenticated-artifact-staging.md).
The submission receipt records intake. Publication, access for other
participants and signatures require their own signed workflow steps.

## Publication records

Apply the `document-publications` migration after the document, asset and submission
migrations. Provision publication authority against an existing assignment.
The private publication capability commits the revision, complete rendition
manifest, publisher grant and receipt together. Its named write checks the
publisher and the original submission, enforces consecutive revisions, and
binds the PMD asset to the staged submission's digest and byte count. The
caller must supply verified rendition metadata. Other principals require
explicit document grants.

Run `node examples/house-buying/portfolio/document-publication-check.mjs`
for the database checks. The signed `publish` capability verifies the publisher's matter assignment
and the source submission, calls the signed `pmd_render` infrastructure
route and records the verified manifest. Deploy the renderer with isolated
file grants and route fuel. Expose only the application workflow to a
caller with publication authority. The private renderer and record routes
stay out of the public alias map. The workspace reads pending publication jobs from the signed case result.
Provision a job for an authorised publisher and an existing submission.
The publisher opens the task, then confirms publication through the signed
action. Grant `deliver:confirm_publication` to the publisher. Use the
`matter_detail_price` read grant after applying all portfolio migrations.
The output disappears after the revision records successfully.

## Independent document approval

Apply the `document-approvals` migration after the publication migration. Provision
a task against an exact revision grant for an assigned approver. The
signed document result exposes whether a task is due, and the shared
document workspace opens its signed approval view. The approval action
checks the current publication and rejects both
the submitter and the publisher. The private receipt write repeats the
checks and binds the decision to the published PMD digest. A new revision
or revoked grant invalidates the offer before it can record a decision.

The approval execution is opened by the assigned approver. Independence
is measured against the principals in the publication receipt. The
approval is a signed application action and records an approval decision
only. Document-signing keys, evidence of a cryptographic document
signature and exchange authority follow their own workflows.

### Participant sign-in

Paste your participant code into **Invite code** and select **Open workspace**.
Use a separate browser profile for each participant. For multiple roles,
retrieve your own invitation from the session organiser. The gateway
checks its digest before exchanging it for a session. Never paste an
operator token or a signing key.

This applies to a provisioned workspace. The legacy full-sale package
cannot be substituted for this profile. It still owns the unported
independent-firm and settlement workflows.

## Settlement decisions in 0.8.0

Install the `settlement-tasks` migration after membership and the coordinator schema.
Grant authorised participants the current `matter_detail_price` read
after the revised offer migration. Only the four flows are public
settlement operations. Never expose the nested record routes or SQL
provider as SDK aliases.

| Flow | Assigned authority | Decision event |
| --- | --- | --- |
| exchange | Coordinator | exchanged |
| complete | Coordinator | completed |
| release_keys | Estate agent | keys_released |
| register | Registrar | registered |

Provision only the applicable invocation, delivery and declared nested
permissions for each principal. The assignment alone gives no authority
to settle. The trusted issuer binds a mandate to a tenant, principal,
case, accepted revision, event and verified handoff digest. Revoke and
replace it if the evidence changes. Never derive a mandate from a browser
request. The synthetic test provisions these inputs independently and
does not qualify the handoff verifier or a legal signature.

The signed flow fixes the event, obtains the identity from the private
record read and waits for that principal's confirmation. The write checks
the same mandate and readiness again inside the transaction that appends
the decision and the coordinator event. Existing completion receipts
remain authoritative for key release and registration. Both can occur
after completion without implying one another.

Run `node examples/house-buying/portfolio/settlement-check.mjs` with
Node 24. The browser test `sdk/tests/house-settlement.mjs ROOT OUT`
expects a disposable synthetic project and a warm loopback gateway.
It checks the four issuer digests before inserting the two synthetic
upstream facts through the coordinator's named fixture statements.
Never run this test against live or retained customer data.

## Revised offers in 0.9.0

Apply the `offer-decisions` migration in addition to the preceding migrations.
The new detail query is `matter_detail_price`. Keep the original signed packages and databases
for pinned releases. Upgrade a private copy before enabling the current reader. Register the three price statements and
the three generated statements from `guard.json` with the
appropriate provider and application permissions. The internal settlement
routes keep their names. A compatible environment needs the new grants
provisioned before activation.

Only expose `matter_portfolio.price_review` to the parties. Require the
invoke and `deliver:price_decision` scopes and the flow's declared
permissions. The proposed revision comes from the coordinator. The
workspace identity must match both the case assignment and participant.
The decision records the exact proposed price and revision. A decline
retires that proposal. Two matching approvals supersede the earlier
offer and trigger the existing coordinator acceptance audit. Neither
action supplies the new legal and finance evidence.

The issuer must issue fresh revision numbers. The older proposal
receiver assumes accepted revision plus one, so a further proposal
after a decline requires issuer migration. Do not reuse a declined
revision. The browser records authenticated decisions only. Signed
delivery between independent firms still needs separate qualification.

## Buyer firm funding tasks

The workspace also reads funding_review.funding_tasks. Provision the
separate signed definition in ../buyerfunding/review with the same
gateway. Bind funding_store to the buyer firm's private SQL provider
instance, with its own data volume and only the four named statements
in the review record plan. Apply its assignments migration to the buyer funding
schema. The provider route requires the explicit invoke grant in the
signed definition, deployment and principal scopes.

Expose only funding_tasks and verify_funding. Allow verify_funding and
deliver:verify_source only for the authorised reviewer. The internal
open and record capabilities are nested calls. For positive gifts the
assignment must identify the same document digest as the current cleared
gift requirement. Apply the migration again to update an older view.
Run node examples/house-buying/buyerfunding/review/check.mjs to test
revocation, changed evidence, stale offers, tenant isolation and replay.

The browser fixture supplies the revised offer and gift clearance to
the firm. The firm records evidence references. A readiness read does
not sign or deliver a cross-firm instruction to the coordinator.

The manual and assisted sale fixtures package only the SQL statements
named in the provider grants. Keep the three earlier detail queries for
installed releases. Run `node scripts/check-house-migration.mjs` from
the repository root to exercise entry, publication and settlement with
both the historical queries and the current price-aware detail query.
