-- Apply transactionally to a fresh database as the migration owner.
BEGIN;
CREATE SCHEMA fastgentic_state;
SET LOCAL search_path = fastgentic_state;
CREATE TABLE tenants(tenant text PRIMARY KEY, schema_version integer NOT NULL);
CREATE TABLE executions(rowid bigint GENERATED ALWAYS AS IDENTITY, tenant text NOT NULL REFERENCES tenants,
    id text NOT NULL, record text NOT NULL, status text NOT NULL, revision bigint NOT NULL,
    fence bigint NOT NULL, parent text, PRIMARY KEY(tenant,id));
CREATE INDEX executions_parent ON executions(tenant,parent);
CREATE TABLE events(tenant text NOT NULL REFERENCES tenants,event_id text NOT NULL,body text NOT NULL,PRIMARY KEY(tenant,event_id));
CREATE TABLE outbox(rowid bigint GENERATED ALWAYS AS IDENTITY,tenant text NOT NULL REFERENCES tenants,event_id text NOT NULL,
    payload text NOT NULL,delivered integer NOT NULL,PRIMARY KEY(tenant,event_id));
CREATE INDEX outbox_pending ON outbox(tenant,rowid) WHERE delivered=0;
CREATE TABLE timers(tenant text NOT NULL,execution text NOT NULL,due bigint NOT NULL,revision bigint NOT NULL,
    payload text NOT NULL,PRIMARY KEY(tenant,execution),FOREIGN KEY(tenant,execution) REFERENCES executions);
CREATE TABLE effects(rowid bigint GENERATED ALWAYS AS IDENTITY,tenant text NOT NULL,execution text NOT NULL,
    effect_id text NOT NULL,target text NOT NULL,input_digest text NOT NULL,state text NOT NULL,receipt text,
    resolved_by text,PRIMARY KEY(tenant,execution,effect_id),FOREIGN KEY(tenant,execution) REFERENCES executions);
COMMIT;
