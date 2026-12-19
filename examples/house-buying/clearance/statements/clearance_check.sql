SELECT EXISTS (
 SELECT 1 FROM clearance_ready
 WHERE tenant=?1 AND actor=?2 AND case_id=?3 AND revision=?4 AND event=?5 AND evidence=?6
) AS eligible,?1 AS tenant,?2 AS actor
