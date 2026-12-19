SELECT CASE WHEN a.case_id IS NULL THEN '' ELSE json_object(
 'case_id',a.case_id,'revision',a.revision,'source',a.source,'amount_pence',a.amount_pence,'evidence',a.evidence
) END AS funding_task,
CASE WHEN a.case_id IS NULL THEN '' ELSE printf('%s · £%,d.%02d · Revision %d · SHA-256 %s',
 CASE a.source WHEN 'mortgage' THEN 'Mortgage' WHEN 'gift' THEN 'Gift' ELSE 'Savings' END,
 a.amount_pence/100,a.amount_pence%100,a.revision,a.evidence) END AS funding_summary
FROM (SELECT 1) LEFT JOIN funding_due a ON a.tenant=?1 AND a.actor=?2 AND a.case_id=?3
ORDER BY CASE a.source WHEN 'mortgage' THEN 1 WHEN 'savings' THEN 2 ELSE 3 END LIMIT 1
