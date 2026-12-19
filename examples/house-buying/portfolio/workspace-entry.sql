BEGIN;
CREATE TABLE IF NOT EXISTS matter_workspace_entry (
  tenant TEXT NOT NULL,
  actor TEXT NOT NULL,
  case_id TEXT NOT NULL,
  perspective TEXT NOT NULL CHECK (perspective IN ('buyer', 'seller')),
  PRIMARY KEY (tenant, actor),
  FOREIGN KEY (tenant, actor, case_id)
    REFERENCES matter_assignment(tenant, actor, case_id) ON DELETE CASCADE
) STRICT;
COMMIT;
