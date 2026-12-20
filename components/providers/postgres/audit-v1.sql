-- Additive upgrade for existing state-v1 installations. Apply as migration owner before switching writers.
BEGIN;
SET LOCAL search_path = fastgentic_state;
CREATE TABLE IF NOT EXISTS execution_audit(tenant TEXT NOT NULL,execution TEXT NOT NULL,handle TEXT NOT NULL,seq BIGINT NOT NULL,at_ms BIGINT NOT NULL,body TEXT NOT NULL,checksum TEXT NOT NULL,PRIMARY KEY(tenant,execution,seq),UNIQUE(tenant,handle,seq));
CREATE INDEX IF NOT EXISTS audit_started ON execution_audit(tenant,seq,at_ms,handle);
CREATE INDEX IF NOT EXISTS audit_cursor ON execution_audit(tenant,handle,checksum);
CREATE OR REPLACE FUNCTION reject_audit_mutation() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN RAISE EXCEPTION 'audit is append only'; END $$;
DROP TRIGGER IF EXISTS audit_no_mutation ON execution_audit;
CREATE TRIGGER audit_no_mutation BEFORE UPDATE OR DELETE OR TRUNCATE ON execution_audit
    FOR EACH STATEMENT EXECUTE FUNCTION reject_audit_mutation();
COMMIT;
