SELECT CASE event WHEN 'exchanged' THEN 'Contracts exchanged'
  WHEN 'completed' THEN 'Sale completed'
  WHEN 'keys_released' THEN 'Keys released'
  WHEN 'registered' THEN 'Simulated registration recorded' END AS decision
FROM matter_decision JOIN completion_event USING(case_id,revision,event,evidence)
JOIN matter_assignment USING(tenant,actor,case_id)
WHERE tenant=?1 AND actor=?2 AND case_id=?3 AND revision=?4 AND event=?5 AND evidence=?6
