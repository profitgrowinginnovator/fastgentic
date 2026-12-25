UPDATE matter_document_review
SET reviewed=1
WHERE tenant=?1 AND actor=?2 AND case_id=?3 AND document_id=?4 AND revision=?5
  AND EXISTS (
    SELECT 1 FROM matter_document_review_current current
    WHERE current.tenant=?1 AND current.actor=?2 AND current.case_id=?3
      AND current.document_id=?4 AND current.revision=?5 AND current.pmd_sha256=?6
  )
