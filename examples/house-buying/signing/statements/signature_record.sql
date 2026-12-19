INSERT INTO signature_receipt(task,actor,proof,digest)
SELECT task,actor,?8,?9 FROM signature_due s
 WHERE tenant=?1 AND actor=?2 AND case_id=?3 AND task=?4 AND subject=?5 AND (actor=peer)=?6 AND prior=?7
 AND EXISTS(SELECT 1 FROM revision_import i WHERE i.task=s.task AND i.digest=s.reviewed)
