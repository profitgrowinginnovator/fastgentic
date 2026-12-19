SELECT EXISTS(SELECT 1 FROM funding_due
 WHERE tenant=?1 AND actor=?2 AND case_id=?3 AND revision=?4 AND source=?5 AND amount_pence=?6 AND evidence=?7)
 AS eligible,?1 AS tenant,?2 AS actor
