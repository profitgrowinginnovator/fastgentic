SELECT EXISTS(SELECT 1 FROM research_grant r JOIN matter_assignment USING(tenant,actor,case_id)
 JOIN active_deal USING(case_id,revision)
 WHERE r.tenant=?1 AND r.actor=?2 AND r.case_id=?3 AND r.revision=?4
 AND NOT EXISTS(SELECT 1 FROM completion_event e WHERE e.case_id=r.case_id AND e.event IN ('exchanged','withdrawn'))) AS eligible
