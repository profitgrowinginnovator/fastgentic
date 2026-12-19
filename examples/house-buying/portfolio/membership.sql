BEGIN;
CREATE TABLE IF NOT EXISTS matter_assignment (
  id INTEGER PRIMARY KEY AUTOINCREMENT CHECK (id BETWEEN 1 AND 9007199254740991),
  tenant TEXT NOT NULL CHECK (length(tenant) BETWEEN 1 AND 128),
  actor TEXT NOT NULL CHECK (length(actor) BETWEEN 1 AND 128),
  case_id TEXT NOT NULL REFERENCES sale(case_id) ON DELETE CASCADE,
  UNIQUE (tenant, actor, case_id)
) STRICT;
CREATE INDEX IF NOT EXISTS matter_assignment_page ON matter_assignment(tenant, actor, id);
CREATE VIEW IF NOT EXISTS portfolio_matter AS
SELECT sale.case_id, sale.address,
  CASE
    WHEN EXISTS (SELECT 1 FROM completion_event WHERE case_id = sale.case_id AND event = 'registered') THEN 'Registered'
    WHEN EXISTS (SELECT 1 FROM completion_event WHERE case_id = sale.case_id AND event = 'withdrawn') THEN 'Withdrawn'
    WHEN EXISTS (SELECT 1 FROM completion_event WHERE case_id = sale.case_id AND event = 'completed') THEN 'Completed'
    WHEN EXISTS (SELECT 1 FROM completion_event WHERE case_id = sale.case_id AND event = 'exchanged') THEN 'Exchanged'
    ELSE 'Before exchange'
  END AS stage
FROM sale;
COMMIT;
