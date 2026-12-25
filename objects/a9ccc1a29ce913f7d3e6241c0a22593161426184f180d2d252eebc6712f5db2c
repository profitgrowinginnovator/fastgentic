SELECT tenant,actor,original,reviewed,format,actor=author AS can_upload,
 EXISTS(SELECT 1 FROM revision_import i WHERE i.task=s.task AND i.digest=s.reviewed) AS received
FROM signature_due s
WHERE tenant=?1 AND actor=?2 AND case_id=?3 AND task=?4
