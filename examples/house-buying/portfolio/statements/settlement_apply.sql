INSERT INTO matter_decision(tenant,actor,case_id,revision,event,evidence)
SELECT tenant,actor,case_id,revision,event,evidence FROM matter_ready
WHERE tenant=?1 AND actor=?2 AND case_id=?3 AND revision=?4 AND event=?5 AND evidence=?6
