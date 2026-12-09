INSERT INTO funding_evidence SELECT case_id,revision,?3,?4 FROM offer
WHERE case_id=?1 AND revision=?2 AND ?3 IN ('mortgage','savings','gift') AND ?4 BETWEEN 0 AND price_pence
ON CONFLICT DO NOTHING
