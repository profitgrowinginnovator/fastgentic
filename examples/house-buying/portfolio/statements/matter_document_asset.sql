SELECT asset.digest, asset.bytes,
  CASE asset.format WHEN 'page' THEN 'image/svg+xml'
    WHEN 'pdf' THEN 'application/pdf' WHEN 'html' THEN 'text/html' ELSE 'text/plain' END AS media_type
FROM matter_assignment assignment
JOIN matter_document_grant grant_record
  ON grant_record.tenant=assignment.tenant AND grant_record.actor=assignment.actor
  AND grant_record.case_id=assignment.case_id
JOIN matter_document document
  ON document.case_id=grant_record.case_id AND document.document_id=grant_record.document_id
  AND document.revision=grant_record.revision
JOIN matter_document_asset asset
  ON asset.case_id=document.case_id AND asset.document_id=document.document_id AND asset.revision=document.revision
WHERE assignment.tenant=?1 AND assignment.actor=?2 AND assignment.case_id=?3
  AND asset.document_id=?4 AND asset.revision=?5 AND asset.format=?6 AND asset.page=?7
  AND (asset.format <> 'pmd' OR asset.digest=document.pmd_sha256)
