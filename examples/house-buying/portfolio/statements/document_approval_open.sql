SELECT ?1 AS tenant, ?2 AS actor,
       coalesce(approval.pmd_sha256, '') AS pmd_sha256,
       approval.pmd_sha256 IS NOT NULL AS eligible
FROM (SELECT 1)
LEFT JOIN matter_document_approval_current approval
  ON approval.tenant=?1 AND approval.actor=?2 AND approval.case_id=?3
  AND approval.document_id=?4 AND approval.revision=?5 AND approval.approved_sha256 IS NULL
