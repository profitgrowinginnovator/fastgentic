# Private evidence review

The shared webchat lets an assigned conveyancer ask about a sale and open a follow-up in the same case. A draft cannot approve an enquiry or authorise exchange.

## Provision an assigned matter

The signed [review application](application.json) gets the current evidence list from the system of record. Another matter, document name, version or reviewer needs a grant and the corresponding immutable source. The application contains no case identifier or document list.

1. Apply [grants.sql](grants.sql) after the portfolio assignment migration. Install both [named statements](statements/) in the coordinator provider. Use a transaction to create the reviewer’s grant and one to four `research_source` rows for that same tenant, actor, case and accepted revision. Each row records a short document name, positive version and lowercase SHA-256 of the original bytes. Derive these values from the approved document register. Never use request parameters for the actor or tenant.
2. For the synthetic rehearsal use the [source manifest](../documents/index.json). Check the buyer firm’s access and the original SHA-256 of each selected file. Version 1 of the property form and title register are available to that firm. Store originals and derivative files outside the signed application.
3. Mount the shared index store’s [read-only snapshot](../../../knowledge/README.md#read-an-immutable-snapshot) at `/binding` with `fs:policy-index`. Give the snapshot the matching tenant, approved reviewer identities and access label `evidence`. Do not mount the legacy MiniLM directory, give the application a writer or enable search over the rest of the dossier.
4. Use the records and flow extensions plus the [advisory](advisory.extension.json) and [knowledge](knowledge.extension.json) descriptors. Bind the qualified WASI P3 guests after checking their hashes. The model endpoint in the example is a loopback test address. Bind any change consistently in the application, extension allowlist, model and deployment grants before signing.
5. Register the shared `policy-index-runtime` and `fastgentic-policy-index-provider` guests under `local.policy-index@1` and `local.policy-index-store@1`. Only the store needs the snapshot mount. Keep both providers, `collection`, `draft`, `research_check` and `model-compose` private. Expose `research_access` to assigned workspace readers and `research` plus `conversation:research` to authorized reviewers only.

The application checks the assignment, active sale revision and lifecycle before retrieval. The resolver binds the documents to that authorized record. The store verifies original bytes and version before the model receives a passage. The resolver reads the authorized set again before returning the answer. A pending offer, withdrawal, exchange, removed grant or changed source set blocks disclosure. The UI shows the first cited name. The model receipt retains all citation names and versions. Collection receipts include the content addresses and locators.

## Migration and rollback

For each new release, stage a separate read-only snapshot and verify that the approved originals match every source grant. Check the authorization and browser results below before switching new work. Retain the old signed binaries, index and execution history for pinned sessions. A rollback restores the prior release with its matching bindings and read-only data. Do not reinterpret old index bytes as the new snapshot format. Never restore a revoked assignment during rollback.

Run `node examples/house-buying/knowledge/review/check.mjs` for statement checks. With an isolated synthetic profile, run `node sdk/tests/house-research.mjs ROOT OUT`, then `node sdk/tests/house-research-access.mjs ROOT`. The optional `--revoke-fixture` on the latter deletes only the disposable test grant. Keep that check away from retained matters.
