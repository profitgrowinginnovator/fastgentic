# PC-15 · Technical examples and shared review desk

The owner included the review desk redesign on 22 December 2026 and requested implementation and completion across PC-13 through PC-15. This is the isolated design worktree. Live qualification, final visual acceptance, distribution, deployment and merge are separate gates.

The [review guide](../prototypes/pc15/README.md) links the eight cases, actual browser results and remaining platform requirements. [Qualification](../prototypes/pc15/qualification.md) records signed components, CLI and frontend digests, the two review rounds and reproduction steps. Product acceptance is open.

## Delivery review

1. The four JSON definitions configure the sample behaviours and presentation. The table, webchat, branding and login changes required shared SDK work.
2. The same client passed issuer sign-in and access denial for the practice desk and an unrelated home sales definition. The table tests include inventory. An independent successful business deployment with a second unrelated signed app is outstanding.
3. The prior frontend needs a new build for these controls. The shared SDK gateway runs unchanged with a history-enabled store. Native gateway sign-in still needs a configured provider and an authorised end-to-end business test.
4. Row decisions and retained page positions remove navigation steps. The temporary local profile and fixed task offers still need replacement with standard installation and durable assignment.
5. Browser checks exercise each result, confirmation, reconnect, offline choice loading, identity denial and logout. Revision conflict, cross-tenant queue isolation, assignment, production performance, rollback and pinned migration are still required.
6. No existing example, SQL or launcher was removed. All existing deployments and historical artifacts remain pinned until migration parity, recovery and retirement review.

The [inventory delta](../prototypes/pc15/inventory.json) supplements the PC-07 ledger. Trace the changed and newly discovered callers before classifying or retiring them. The remaining scope includes records, typed rules, configurable agent advice, event continuations, shared approval and evidence revisions, embedded clients and the technical examples in the [active brief](../../prs/PRs/PC-15-small-examples.md). PC-13 and PC-14 acceptance remain dependencies.
