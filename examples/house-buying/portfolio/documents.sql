BEGIN;
CREATE TABLE IF NOT EXISTS matter_document (
  id INTEGER PRIMARY KEY AUTOINCREMENT CHECK (id BETWEEN 1 AND 9007199254740991),
  case_id TEXT NOT NULL REFERENCES sale(case_id) ON DELETE CASCADE,
  document_id TEXT NOT NULL CHECK (length(document_id) BETWEEN 1 AND 96 AND document_id NOT GLOB '*[^a-zA-Z0-9_-]*'),
  revision INTEGER NOT NULL CHECK (revision BETWEEN 1 AND 9007199254740991),
  title TEXT NOT NULL CHECK (length(CAST(title AS BLOB)) BETWEEN 1 AND 120),
  pmd_sha256 TEXT NOT NULL CHECK (length(pmd_sha256) = 64 AND pmd_sha256 NOT GLOB '*[^0-9a-f]*'),
  body TEXT NOT NULL CHECK (length(CAST(body AS BLOB)) BETWEEN 1 AND 4096),
  UNIQUE (case_id, document_id, revision)
) STRICT;
CREATE TABLE IF NOT EXISTS matter_document_grant (
  tenant TEXT NOT NULL,
  actor TEXT NOT NULL,
  case_id TEXT NOT NULL,
  document_id TEXT NOT NULL,
  revision INTEGER NOT NULL,
  PRIMARY KEY (tenant, actor, case_id, document_id, revision),
  FOREIGN KEY (tenant, actor, case_id)
    REFERENCES matter_assignment(tenant, actor, case_id) ON DELETE CASCADE,
  FOREIGN KEY (case_id, document_id, revision)
    REFERENCES matter_document(case_id, document_id, revision) ON DELETE CASCADE
) STRICT;
CREATE TRIGGER IF NOT EXISTS matter_document_revision_immutable
BEFORE UPDATE ON matter_document BEGIN
  SELECT RAISE(ABORT, 'Create a new document revision');
END;
CREATE TRIGGER IF NOT EXISTS matter_document_revision_no_replace
BEFORE INSERT ON matter_document
WHEN EXISTS (
  SELECT 1 FROM matter_document
  WHERE id = NEW.id OR (case_id = NEW.case_id AND document_id = NEW.document_id AND revision = NEW.revision)
) BEGIN
  SELECT RAISE(ABORT, 'Document revision already exists');
END;
COMMIT;
