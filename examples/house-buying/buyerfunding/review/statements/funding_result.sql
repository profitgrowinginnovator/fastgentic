SELECT changes()=1 AND d.evidence IS NOT NULL AS recorded,
 CASE WHEN d.evidence IS NULL THEN 'Verification unavailable' ELSE 'Funding evidence confirmed' END AS decision,
 CASE WHEN d.evidence IS NULL THEN '' ELSE printf('%d of 3 · £%,d.%02d',
 count(f.source),sum(f.amount_pence)/100,sum(f.amount_pence)%100) END AS balance
FROM (SELECT 1) LEFT JOIN funding_decision d ON changes()=1 AND d.tenant=?1 AND d.actor=?2
 AND d.case_id=?3 AND d.revision=?4 AND d.source=?5 AND d.amount_pence=?6 AND d.evidence=?7
LEFT JOIN funding_evidence f ON f.case_id=d.case_id AND f.revision=d.revision AND f.evidence IS NOT NULL
