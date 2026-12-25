UPDATE matter_document_approval
SET approved_sha256=?6
WHERE tenant=?1 AND actor=?2 AND case_id=?3 AND document_id=?4 AND revision=?5
  AND approved_sha256 IS NULL AND EXISTS (
    SELECT 1 FROM matter_document_approval_current current
    WHERE current.tenant=?1 AND current.actor=?2 AND current.case_id=?3
      AND current.document_id=?4 AND current.revision=?5 AND current.pmd_sha256=?6
  )
