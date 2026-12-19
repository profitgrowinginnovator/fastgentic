SELECT receipt.document_id, receipt.revision, receipt.pmd_sha256
FROM matter_publication_receipt receipt
JOIN matter_publication_authority authority USING (tenant,actor,case_id)
JOIN matter_assignment assignment USING (tenant,actor,case_id)
JOIN matter_document_grant access USING (tenant,actor,case_id,document_id,revision)
WHERE receipt.tenant=?1 AND receipt.actor=?2 AND receipt.submitter=?3
  AND receipt.case_id=?4 AND receipt.request_id=?5 AND receipt.document_id=?6
  AND receipt.revision=?7 AND receipt.pmd_sha256=?8
