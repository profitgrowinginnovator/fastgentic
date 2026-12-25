SELECT receipt.pmd_sha256, receipt.byte_count
FROM matter_document_submission receipt
JOIN matter_assignment assignment USING (tenant,actor,case_id)
WHERE receipt.tenant=?1 AND receipt.actor=?2 AND receipt.case_id=?3
  AND receipt.request_id=?4 AND receipt.pmd_sha256=?5 AND receipt.byte_count=?6
