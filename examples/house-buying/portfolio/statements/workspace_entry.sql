SELECT coalesce(e.case_id, '') AS case_id,
       coalesce(m.address, '') AS address,
       coalesce(m.stage, '') AS stage,
       CASE WHEN e.case_id IS NULL THEN 'portfolio' ELSE 'single' END AS layout,
       CASE e.perspective WHEN 'buyer' THEN 'Your purchase'
         WHEN 'seller' THEN 'Your sale' ELSE '' END AS workspace_title
FROM (SELECT ?1 AS tenant, ?2 AS actor) identity
LEFT JOIN (
  SELECT entry.tenant, entry.actor, entry.case_id, entry.perspective
  FROM matter_workspace_entry entry
  JOIN matter_assignment assigned USING (tenant, actor, case_id)
) e ON e.tenant = identity.tenant AND e.actor = identity.actor
LEFT JOIN portfolio_matter m ON m.case_id = e.case_id
