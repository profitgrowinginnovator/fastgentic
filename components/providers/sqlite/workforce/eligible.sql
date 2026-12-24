-- Scope before counting, cursor selection or paging. Permissions are checked
-- again against current state by each mutation in the same transaction.
SELECT i.task, i.state, count(*) OVER (), sum(i.assignee=?2) OVER (), sum(i.due<=?5) OVER ()
FROM work_item i
JOIN worker w ON w.tenant=i.tenant AND w.actor=?2 AND w.active=1
 AND w.firm=json_extract(i.state,'$.policy.firm')
JOIN qualification q ON q.tenant=w.tenant AND q.actor=w.actor
 AND q.jurisdiction=json_extract(i.state,'$.policy.jurisdiction')
 AND q.skill=json_extract(i.state,'$.policy.skill')
JOIN clearance c ON c.tenant=w.tenant AND c.actor=w.actor
 AND c.case_id=json_extract(i.state,'$.proposal.subject')
JOIN worker_role r ON r.tenant=w.tenant AND r.actor=w.actor
 AND r.role=CASE WHEN json_extract(i.state,'$.escalated') OR (i.terminal=0 AND i.due<=?5)
 THEN json_extract(i.state,'$.policy.escalation_role') ELSE json_extract(i.state,'$.policy.role') END
WHERE i.tenant=?1 AND i.requester<>?2 AND i.terminal=?3
 AND (?3 OR EXISTS(SELECT 1 FROM work_evidence e WHERE e.tenant=i.tenant
   AND e.subject=json_extract(i.state,'$.proposal.subject')
   AND e.document=json_extract(i.state,'$.proposal.document') AND e.current=1))
 AND i.queue IN (SELECT value FROM json_each(?4))
 AND (?3 OR (i.expiry>?5 AND ((i.due<=?5 AND NOT json_extract(i.state,'$.escalated'))
 OR NOT EXISTS(SELECT 1 FROM json_each(i.state,'$.votes') WHERE value=?2))))
 AND i.task>?6
ORDER BY CASE WHEN ?7 THEN i.due ELSE 0 END,i.task LIMIT ?8 OFFSET ?9
