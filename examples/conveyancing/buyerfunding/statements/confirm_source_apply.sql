INSERT INTO funding_evidence SELECT case_id,revision,?3,?4,?5 FROM offer
WHERE case_id=?1 AND revision=?2 AND ?3 IN ('mortgage','savings','gift') AND ?4 BETWEEN 0 AND price_pence
AND length(?5)=64 AND ?5 NOT GLOB '*[^0-9a-f]*'
ON CONFLICT(case_id,revision,source) DO UPDATE SET evidence=excluded.evidence
WHERE funding_evidence.evidence IS NULL AND funding_evidence.amount_pence=excluded.amount_pence
