BEGIN;
CREATE TABLE IF NOT EXISTS matter_document_review (
  tenant TEXT NOT NULL,
  actor TEXT NOT NULL,
  case_id TEXT NOT NULL,
  document_id TEXT NOT NULL,
  revision INTEGER NOT NULL,
  reviewed INTEGER NOT NULL DEFAULT 0 CHECK (reviewed IN (0,1)),
  PRIMARY KEY (tenant, actor, case_id, document_id, revision),
  FOREIGN KEY (tenant, actor, case_id, document_id, revision)
    REFERENCES matter_document_grant(tenant, actor, case_id, document_id, revision) ON DELETE CASCADE
) STRICT;
CREATE VIEW IF NOT EXISTS matter_document_review_current AS
SELECT review.*, doc.pmd_sha256
FROM matter_document_review review
JOIN matter_assignment assignment USING (tenant,actor,case_id)
JOIN matter_document_grant access USING (tenant,actor,case_id,document_id,revision)
JOIN matter_document doc USING (case_id,document_id,revision)
WHERE NOT EXISTS (
  SELECT 1 FROM matter_document newer
  WHERE newer.case_id=doc.case_id AND newer.document_id=doc.document_id AND newer.revision>doc.revision
);
COMMIT;
