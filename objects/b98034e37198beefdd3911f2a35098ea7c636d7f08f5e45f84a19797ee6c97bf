SELECT p.case_id, p.revision, p.price_pence, p.status
FROM offer AS p JOIN offer AS a ON a.case_id = p.case_id AND a.revision = ?2
WHERE p.case_id = ?1 AND a.status = 'accepted' AND p.revision = a.revision + 1
  AND p.status = 'proposed' AND p.price_pence = ?3
