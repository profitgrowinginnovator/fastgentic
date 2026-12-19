SELECT i.digest,i.byte_count FROM revision_import i JOIN signature_due s USING(task)
WHERE tenant=?1 AND actor=?2 AND actor=author AND case_id=?3 AND task=?4
 AND reviewed=i.digest AND i.digest=?5 AND i.byte_count=?6
