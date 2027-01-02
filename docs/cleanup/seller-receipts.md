# Seller receipt reads

The synthetic fixture generates these reads from the statement metadata
and pinned filters. The signed seller deployment still checks authority
for each action. Retained sessions keep their original grants and files.

- examples/house-buying/sellerfirm/statements/accept_receipt.sql
- examples/house-buying/sellerfirm/statements/authorise_receipt.sql
- examples/house-buying/sellerfirm/statements/document_version_projection.sql
- examples/house-buying/sellerfirm/statements/draft_source.sql
- examples/house-buying/sellerfirm/statements/raise_get.sql
- examples/house-buying/sellerfirm/statements/reopen_receipt.sql
- examples/house-buying/sellerfirm/statements/respond_receipt.sql
- examples/house-buying/sellerfirm/statements/search_source.sql
- examples/house-buying/sellerfirm/statements/upload_receipt.sql

Run `node scripts/check-seller-recovery.mjs` to verify all nine historical
queries, including the original line break before WHERE in the question
lookup. The test exercises both source documents, prior revision checks,
rollback before each transition, replay and six immutable revisions after
a backup and restore. Independent reviewer /root/review checks the removal.

At 92736727, /root/review approved all nine seller removals and
rechecked the shared installer and test changes for the prior 21.
Existing coordinator and seller deployments retain their signed grants.
