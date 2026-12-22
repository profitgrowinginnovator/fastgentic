# PC-15 · Technical examples and shared review desk

The owner included the review desk redesign on 22 December 2026 and requested implementation and completion across PC-13 through PC-15. This is the isolated design worktree. Live qualification, final visual acceptance, distribution, deployment and merge are separate gates.

The [review guide](../prototypes/pc15/README.md) links the eight cases, actual browser results and remaining platform requirements. [Qualification](../prototypes/pc15/qualification.md) records signed components, CLI and frontend digests, the review rounds and reproduction steps. Product acceptance is open.

## Local sign-in and case progression

After approval of the original design, the owner requested code-only local access, automatic terminal display and continued work after a decision. The signed applications now use additional conditional human waits. In the shared webchat, each returned choice is checked against current issued actions, and a reopened inline panel reconciles the current execution with its presentation revision. This is a practice session with static starting offers. Stages and outcomes are retained when going back to the desk. A new login starts a new practice session. The new screens still require owner review.

The reviewer requested corrections to interrupted-response handling and operator exclusion at `fd2380e`. The local prototype review passed at `f8d60ce`. The installed-demo path now checks the mapped actor as well as the credential name at `9e7b032`. The [test record](../prototypes/pc15/qualification.md#follow-up-verification) includes the qualified scope and the remaining boundaries.

## Delivery review

1. The four JSON definitions configure the sample behaviours and presentation. The table, webchat, branding and login changes required shared SDK work.
2. The same client passed issuer sign-in and access denial for the practice desk and an unrelated home sales definition. The table tests include inventory. An independent successful business deployment with a second unrelated signed app is outstanding.
3. The prior frontend needs a new build for these controls. The shared SDK gateway runs unchanged with a history-enabled store. Native gateway sign-in still needs a configured provider and an authorised end-to-end business test.
4. Row decisions and retained page positions remove navigation steps. The temporary local profile and fixed task offers still need replacement with standard installation and durable assignment.
5. Browser checks exercise each result, confirmation, reconnect, offline choice loading, identity denial and logout. Revision conflict, cross-tenant queue isolation, assignment, production performance, rollback and pinned migration are still required.
6. No existing example, SQL or launcher was removed. All existing deployments and historical artifacts remain pinned until migration parity, recovery and retirement review.

The [inventory delta](../prototypes/pc15/inventory.json) supplements the PC-07 ledger. Trace the changed and newly discovered callers before classifying or retiring them. The remaining scope includes records, typed rules, configurable agent advice, event continuations, shared approval and evidence revisions, embedded clients and the technical examples in the [active brief](../../prs/PRs/PC-15-small-examples.md). PC-13 and PC-14 acceptance remain dependencies.

## First caller trace

At `5717f816` the standalone ledger groups into five invoice statements, one network read, one embedded seed, 20 travel statements and 140 house-buying statements. None has a retirement decision. The seven small-example files have active consumers beyond their example directories.

| Input | Active path and parity requirement |
| --- | --- |
| `examples/invoice/statements/create_supplier.sql` and `create_invoice.sql` | `crates/kernel/tests/invoice.rs` applies schema migrations and exercises restart and transaction behaviour. `scripts/pr10/postgres-profile.py` loads the same catalogue. Preserve supplier references, uniqueness, migration replay and conflict detection. |
| `examples/invoice/statements/add_supplier.sql` | The same kernel test and PostgreSQL setup initialise supplier data. Import supplier IDs before invoices. Verify ownership mapping separately because the original table records only the ID. |
| `examples/invoice/statements/save_invoice.sql` and `find_invoice.sql` | The save capability in `examples/invoice/application.json` uses these names. `scripts/build-invoice.py` and `crates/distribution/src/source_build.rs` grant their scopes. `src/operations/site.rs` tests object integrity and `scripts/pr10/probe-egress.py` checks scope denial. Preserve all those tests through the change of grant and plan. |
| `examples/network/read_node.sql` | Network application, dispatch and profile bindings use the read permission. `examples/network/incident.mjs`, `scripts/pr12/fixture.py` and `scripts/demos/network.mjs` install the file. Explorer has a separate fixture at `examples/explorer/fixture.mjs`. Keep node, link and engineer projections under the existing principal restrictions. |
| `examples/embedded-react/release/seed.sql` | The embedded release bundle and `scripts/demos/network.mjs` build the device database, distribute the read and package onboarding. Replace the seed and the reader together. Check the same synthetic device after restart through both clients. |

Use [PC-07](PR-PC-07.md#legacy-rehearsals) as the historical rehearsal. Its records tests consume [invoice](../../examples/invoice/records.json) and [device](../../examples/network/records.json) plans. The test-only [intake](../../crates/compiler/tests/records/intake.json) takes an already computed total and an independent reviewer. The shipped intake takes line items and a caller approval flag. Substituting that test alone would lose the line calculation. Preserve the integer sum and limits, add independent assignment, then test rejection without a write and an approved replay with exactly one finalised record. Retain the old database until a scoped read-only comparison and rollback rehearsal both pass.

The browser packaging in `scripts/demos/invoice.mjs` still bundles the boolean-check JSX and HTML. The network packaging builds `examples/onboarding/application.json` and the embedded manifest pins its component. Current onboarding returns a stage based on consent. Preserve both outputs for existing callers while separately proving event delivery, human wait and continuation for new users.

Reproduce the literal reference scan from the repository root. Directory installation, inclusion and generated SQL require further tracing before any removal.

```sh
rg -l 'add_supplier|find_invoice|create_supplier|save_invoice|create_invoice|read_node|seed\.sql' examples scripts crates src
rg -l 'approval-workspace|approval\.jsx|approval\.html|examples/onboarding' examples scripts crates src
```
