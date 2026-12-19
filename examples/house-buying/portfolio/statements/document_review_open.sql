SELECT tenant, actor, pmd_sha256
FROM matter_document_review_current
WHERE tenant=?1 AND actor=?2 AND case_id=?3 AND document_id=?4 AND revision=?5 AND reviewed=0
