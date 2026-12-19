INSERT INTO matter_document_submission (tenant, actor, case_id, request_id, pmd_sha256, byte_count)
SELECT request.tenant, request.actor, request.case_id, request.request_id, ?5, ?6
FROM matter_document_request request
JOIN matter_assignment assignment USING (tenant,actor,case_id)
WHERE request.tenant=?1 AND request.actor=?2 AND request.case_id=?3
  AND request.request_id=?4 AND request.is_open=1
ON CONFLICT (tenant,actor,case_id,request_id,pmd_sha256) DO NOTHING
