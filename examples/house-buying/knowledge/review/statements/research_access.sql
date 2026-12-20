SELECT g.actor IS NOT NULL AS eligible,
 CASE WHEN g.actor IS NULL THEN '' ELSE json_object(
   'case_id',g.case_id,'revision',g.revision,
   'question','What evidence should we request about the extension and the restrictive covenant?'
 ) END AS research_task,
 coalesce(g.revision,0) AS current_revision
FROM (SELECT 1) LEFT JOIN (
 SELECT r.* FROM research_grant r JOIN matter_assignment USING(tenant,actor,case_id)
 JOIN active_deal USING(case_id,revision)
 WHERE (SELECT count(*) FROM research_source s WHERE s.tenant=r.tenant AND s.actor=r.actor AND s.case_id=r.case_id AND s.revision=r.revision) BETWEEN 1 AND 4
 AND NOT EXISTS(SELECT 1 FROM completion_event e WHERE e.case_id=r.case_id AND e.event IN ('exchanged','withdrawn'))
) g ON g.tenant=?1 AND g.actor=?2 AND g.case_id=?3
