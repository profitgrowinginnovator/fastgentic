SELECT d.case_id, d.original_flight, d.preference, d.choice, d.status,
       COALESCE(r.offers, '[]') AS offers, COALESCE(r.policy, '{}') AS policy,
       COALESCE(r.recommendation, '') AS recommendation, COALESCE(r.explanation, '') AS explanation,
       COALESCE(b.reference, '') AS reference,
       (SELECT json_group_array(event) FROM (
            SELECT event FROM case_history WHERE case_id=d.case_id ORDER BY sequence
       )) AS history
FROM disruption d LEFT JOIN case_research r USING(case_id)
LEFT JOIN case_booking b USING(case_id)
WHERE d.case_id=?1
