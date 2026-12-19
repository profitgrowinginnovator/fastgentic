INSERT INTO funding_decision(tenant,actor,case_id,revision,source,amount_pence,evidence)
SELECT tenant,actor,case_id,revision,source,amount_pence,evidence FROM funding_due
WHERE tenant=?1 AND actor=?2 AND case_id=?3 AND revision=?4 AND source=?5 AND amount_pence=?6 AND evidence=?7
