SELECT r.case_id IS NOT NULL AS eligible, ?1 AS tenant,?2 AS actor,coalesce(r.perspective,'') AS perspective
FROM (SELECT 1) LEFT JOIN matter_price_review r
 ON r.tenant=?1 AND r.actor=?2 AND r.case_id=?3 AND r.revision=?4 AND r.price_pence=?5
