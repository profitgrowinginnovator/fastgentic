BEGIN;

CREATE TABLE IF NOT EXISTS matter_document_approval (
  tenant TEXT NOT NULL,
  actor TEXT NOT NULL,
  case_id TEXT NOT NULL,
  document_id TEXT NOT NULL,
  revision INTEGER NOT NULL,
  approved_sha256 TEXT CHECK (
    approved_sha256 IS NULL OR
    (length(approved_sha256)=64 AND approved_sha256 NOT GLOB '*[^0-9a-f]*')
  ),
  PRIMARY KEY (tenant,actor,case_id,document_id,revision),
  FOREIGN KEY (tenant,actor,case_id,document_id,revision)
    REFERENCES matter_document_grant(tenant,actor,case_id,document_id,revision) ON DELETE CASCADE,
  FOREIGN KEY (case_id,document_id,revision)
    REFERENCES matter_publication_receipt(case_id,document_id,revision) ON DELETE CASCADE
) STRICT;

CREATE VIEW IF NOT EXISTS matter_document_approval_current AS
SELECT approval.*, publication.pmd_sha256
FROM matter_document_approval approval
JOIN matter_assignment assignment USING (tenant,actor,case_id)
JOIN matter_document_grant access USING (tenant,actor,case_id,document_id,revision)
JOIN matter_publication_receipt publication USING (tenant,case_id,document_id,revision)
JOIN matter_document document USING (case_id,document_id,revision)
WHERE approval.actor <> publication.actor AND approval.actor <> publication.submitter
  AND publication.pmd_sha256=document.pmd_sha256
  AND NOT EXISTS (
    SELECT 1 FROM matter_document newer
    WHERE newer.case_id=document.case_id AND newer.document_id=document.document_id
      AND newer.revision>document.revision
  );

COMMIT;
