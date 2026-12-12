INSERT INTO offer(case_id,revision,price_pence,status)
SELECT case_id,revision+1,?3,'proposed' FROM offer
WHERE case_id=?1 AND revision=?2-1 AND status='accepted'
AND ?3 BETWEEN 1 AND 100000000000 AND ?3<>price_pence
ON CONFLICT(case_id,revision) DO NOTHING
