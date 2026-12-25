SELECT assignment.id, matter.case_id, matter.address, matter.stage
FROM matter_assignment AS assignment
JOIN portfolio_matter AS matter ON matter.case_id = assignment.case_id
WHERE assignment.tenant = ?1 AND assignment.actor = ?2 AND assignment.id > ?3
ORDER BY assignment.id
LIMIT 26
