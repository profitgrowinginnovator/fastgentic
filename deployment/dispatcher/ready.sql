-- Install as the migration owner using psql variables tenant, actor and reader.
CREATE SCHEMA fg_dispatch;
REVOKE ALL ON SCHEMA fg_dispatch FROM PUBLIC;
CREATE VIEW fg_dispatch.ready WITH (security_barrier = true) AS
SELECT id, rowid AS sequence
FROM fastgentic_state.executions
WHERE tenant = :'tenant' AND record::jsonb ->> 'actor' = :'actor'
  AND (status = 'Runnable'
       OR (status = 'Running' AND (record::jsonb ->> 'lease_until')::bigint
           <= floor(extract(epoch FROM statement_timestamp()) * 1000)::bigint));
GRANT USAGE ON SCHEMA fg_dispatch TO :"reader";
GRANT SELECT ON fg_dispatch.ready TO :"reader";
