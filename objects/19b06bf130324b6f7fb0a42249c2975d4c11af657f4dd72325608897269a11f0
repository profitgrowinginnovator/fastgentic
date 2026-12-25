SELECT request.tenant, request.actor
FROM matter_document_request request
JOIN matter_assignment assignment USING (tenant,actor,case_id)
WHERE request.tenant=?1 AND request.actor=?2 AND request.case_id=?3
  AND request.request_id=?4 AND request.is_open=1
