INSERT INTO disruption(case_id, original_flight, preference)
SELECT ?1, ?2, ?3 WHERE length(?1) BETWEEN 1 AND 80 AND ?2 = 'FG101'
AND length(?3) BETWEEN 1 AND 500 AND NOT EXISTS (
    SELECT 1 FROM disruption WHERE case_id = ?1
)
