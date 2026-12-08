-- Bind tenant and actor from the authenticated context and now from the trusted clock.
UPDATE offer SET assignee = :actor, revision = revision + 1
WHERE tenant = :tenant AND task = :task AND revision = :revision AND assignee IS NULL
  AND NOT EXISTS (SELECT 1 FROM review r WHERE r.tenant=offer.tenant AND r.task=offer.task AND r.phase <> 'claimed')
  AND deadline > :now
  AND EXISTS (
    SELECT 1 FROM worker w
    JOIN qualification q USING (tenant, actor)
    JOIN clearance c USING (tenant, actor)
    WHERE w.tenant = offer.tenant AND w.actor = :actor AND w.active = 1
      AND w.firm = offer.firm AND c.case_id = offer.case_id
      AND q.jurisdiction = offer.jurisdiction AND q.skill = offer.skill
      AND w.capacity > (SELECT count(*) FROM offer held
                        WHERE held.tenant = w.tenant AND held.assignee = w.actor AND held.deadline > :now)
  )
RETURNING revision;
