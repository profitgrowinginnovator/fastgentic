INSERT INTO revision_import(task,digest,byte_count)
SELECT task,reviewed,?6 FROM signature_due
WHERE tenant=?1 AND actor=?2 AND actor=author AND case_id=?3 AND task=?4 AND reviewed=?5
ON CONFLICT(task) DO NOTHING
