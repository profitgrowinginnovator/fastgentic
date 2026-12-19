SELECT changes()=1 AND d.event IS NOT NULL AS recorded,
       CASE d.event WHEN 'exchanged' THEN 'Contracts exchanged'
          WHEN 'completed' THEN 'Sale completed'
          WHEN 'keys_released' THEN 'Keys released'
          WHEN 'registered' THEN 'Simulated registration recorded'
          ELSE 'Decision unavailable' END AS decision
FROM (SELECT 1) LEFT JOIN matter_decision d
 ON changes()=1 AND d.tenant=?1 AND d.actor=?2 AND d.case_id=?3
 AND d.revision=?4 AND d.event=?5 AND d.evidence=?6
