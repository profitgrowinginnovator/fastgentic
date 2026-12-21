SELECT count(*) BETWEEN 1 AND 4 AS eligible,
 CASE WHEN count(*) BETWEEN 1 AND 4
 THEN json_group_object(s.name,json_object('version',s.version,'sha256',s.sha256))
 ELSE '{}' END AS sources
FROM research_source s
JOIN research_grant r USING(tenant,actor,case_id,revision)
JOIN matter_assignment USING(tenant,actor,case_id)
JOIN active_deal USING(case_id,revision)
WHERE s.tenant=?1 AND s.actor=?2 AND s.case_id=?3 AND s.revision=?4
AND NOT EXISTS(SELECT 1 FROM completion_event e WHERE e.case_id=s.case_id AND e.event IN ('exchanged','withdrawn'))
