INSERT INTO case_research(case_id,offers,policy,recommendation,explanation)
SELECT ?1,?2,?3,?4,?5 WHERE EXISTS (
    SELECT 1 FROM disruption WHERE case_id=?1 AND status='awaiting_choice'
) ON CONFLICT(case_id) DO NOTHING
