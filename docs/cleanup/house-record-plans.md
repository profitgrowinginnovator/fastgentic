# Shared record plan review

The 90 remaining sources at d09eb6b0 move into ten versioned record plans.
The offline fixture compiler generates parameterised provider operations,
indexes, tables, views and transactional audit triggers. New operation
permissions bind the logical name and compiled bytes. Existing installations
keep their original provider files. No live store is opened or upgraded.

Run scripts/check-house-migration.mjs and the full migration inventory.
The original hashes and the canonical token hashes are recorded in
[the comparison ledger](../evidence/pc17/record-plans.tsv). To repeat the
direct comparison, set FASTGENTIC_PRIOR_RECORDS to a file URL ending in
/examples/house-buying/ from d09eb6b0 and run
`node --test sdk/tests/house-record-plan.test.mjs`.
The comparison preserves literals and parameter order and ignores comments,
case outside strings, whitespace and the final statement terminator.
Independent reviewer /root/review checks these retirements.

- examples/house-buying/buyerfunding/review/assignments.sql
- examples/house-buying/buyerfunding/review/statements/funding_open.sql
- examples/house-buying/buyerfunding/review/statements/funding_record.sql
- examples/house-buying/buyerfunding/review/statements/funding_result.sql
- examples/house-buying/buyerfunding/review/statements/funding_tasks.sql
- examples/house-buying/buyerfunding/schema.sql
- examples/house-buying/buyerfunding/statements/buyer_readiness_receipt.sql
- examples/house-buying/buyerfunding/statements/confirm_source_apply.sql
- examples/house-buying/buyerfunding/statements/confirm_source_receipt.sql
- examples/house-buying/buyerfunding/statements/propose_offer.sql
- examples/house-buying/buyerfunding/statements/read_balance.sql
- examples/house-buying/buyerfunding/statements/read_finding.sql
- examples/house-buying/buyerfunding/statements/read_proposal.sql
- examples/house-buying/clearance/schema.sql
- examples/house-buying/clearance/statements/clearance_tasks.sql
- examples/house-buying/coordinator/schema.sql
- examples/house-buying/coordinator/statements/accept.sql
- examples/house-buying/coordinator/statements/accepted.sql
- examples/house-buying/coordinator/statements/buyer_legal_get.sql
- examples/house-buying/coordinator/statements/buyer_legal_set.sql
- examples/house-buying/coordinator/statements/case_blockers_get.sql
- examples/house-buying/coordinator/statements/case_status_get.sql
- examples/house-buying/coordinator/statements/create_case_set.sql
- examples/house-buying/coordinator/statements/date_reached_get.sql
- examples/house-buying/coordinator/statements/date_reached_set.sql
- examples/house-buying/coordinator/statements/exchange_set.sql
- examples/house-buying/coordinator/statements/instruct_buyer_set.sql
- examples/house-buying/coordinator/statements/instruct_seller_set.sql
- examples/house-buying/coordinator/statements/receive_proposal.sql
- examples/house-buying/coordinator/statements/reconcile_set.sql
- examples/house-buying/coordinator/statements/report_fraud_set.sql
- examples/house-buying/coordinator/statements/require_proposal.sql
- examples/house-buying/coordinator/statements/seller_legal_get.sql
- examples/house-buying/coordinator/statements/seller_legal_set.sql
- examples/house-buying/coordinator/statements/set_date_set.sql
- examples/house-buying/coordinator/statements/supersede.sql
- examples/house-buying/coordinator/statements/verify_payee_set.sql
- examples/house-buying/knowledge/review/grants.sql
- examples/house-buying/knowledge/review/statements/research_access.sql
- examples/house-buying/knowledge/review/statements/research_check.sql
- examples/house-buying/portal/assigned_case_get.sql
- examples/house-buying/portal/case-cursor.sql
- examples/house-buying/portal/exchange-ready.sql
- examples/house-buying/portfolio/document-approvals.sql
- examples/house-buying/portfolio/document-assets.sql
- examples/house-buying/portfolio/document-publications.sql
- examples/house-buying/portfolio/document-reviews.sql
- examples/house-buying/portfolio/document-submissions.sql
- examples/house-buying/portfolio/documents.sql
- examples/house-buying/portfolio/membership.sql
- examples/house-buying/portfolio/offer-decisions.sql
- examples/house-buying/portfolio/settlement-tasks.sql
- examples/house-buying/portfolio/statements/document_approval_open.sql
- examples/house-buying/portfolio/statements/document_approval_receipt.sql
- examples/house-buying/portfolio/statements/document_approval_record.sql
- examples/house-buying/portfolio/statements/document_publication_open.sql
- examples/house-buying/portfolio/statements/document_publication_receipt.sql
- examples/house-buying/portfolio/statements/document_publication_record.sql
- examples/house-buying/portfolio/statements/document_review_open.sql
- examples/house-buying/portfolio/statements/document_review_receipt.sql
- examples/house-buying/portfolio/statements/document_review_record.sql
- examples/house-buying/portfolio/statements/document_submission_open.sql
- examples/house-buying/portfolio/statements/document_submission_receipt.sql
- examples/house-buying/portfolio/statements/document_submission_record.sql
- examples/house-buying/portfolio/statements/matter_detail_price.sql
- examples/house-buying/portfolio/statements/matter_document.sql
- examples/house-buying/portfolio/statements/matter_document_asset.sql
- examples/house-buying/portfolio/statements/matter_documents.sql
- examples/house-buying/portfolio/statements/matter_page.sql
- examples/house-buying/portfolio/statements/price_open.sql
- examples/house-buying/portfolio/statements/price_receipt.sql
- examples/house-buying/portfolio/statements/price_record.sql
- examples/house-buying/portfolio/statements/workspace_entry.sql
- examples/house-buying/portfolio/workspace-entry.sql
- examples/house-buying/sellerfirm/schema.sql
- examples/house-buying/sellerfirm/statements/compare_versions_projection.sql
- examples/house-buying/sellerfirm/statements/raise_set.sql
- examples/house-buying/sellerfirm/statements/upload_write.sql
- examples/house-buying/signing/assignments.sql
- examples/house-buying/signing/delivery/schema.sql
- examples/house-buying/signing/delivery/statements/delivery_pair.sql
- examples/house-buying/signing/delivery/statements/delivery_record.sql
- examples/house-buying/signing/delivery/statements/delivery_result.sql
- examples/house-buying/signing/statements/revision_open.sql
- examples/house-buying/signing/statements/revision_receipt.sql
- examples/house-buying/signing/statements/revision_record.sql
- examples/house-buying/signing/statements/signature_check.sql
- examples/house-buying/signing/statements/signature_record.sql
- examples/house-buying/signing/statements/signature_result.sql
- examples/house-buying/signing/statements/signature_tasks.sql
