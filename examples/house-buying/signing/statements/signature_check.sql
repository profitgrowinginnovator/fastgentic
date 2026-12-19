SELECT s.task IS NOT NULL AS eligible,?1 AS tenant,?2 AS actor,coalesce(s.prior,'') AS prior
FROM (SELECT 1) LEFT JOIN signature_due s
 ON s.tenant=?1 AND s.actor=?2 AND s.case_id=?3 AND s.task=?4 AND s.subject=?5 AND (s.actor=s.peer)=?6
 AND EXISTS(SELECT 1 FROM revision_import i WHERE i.task=s.task AND i.digest=s.reviewed)
