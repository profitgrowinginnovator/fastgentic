BEGIN;
CREATE TABLE IF NOT EXISTS matter_document_asset (
  case_id TEXT NOT NULL,
  document_id TEXT NOT NULL,
  revision INTEGER NOT NULL,
  format TEXT NOT NULL CHECK (format IN ('pmd','pdf','html','page')),
  page INTEGER NOT NULL CHECK (
    (format = 'page' AND page BETWEEN 1 AND 24) OR (format <> 'page' AND page = 0)
  ),
  digest TEXT NOT NULL CHECK (length(digest) = 64 AND digest NOT GLOB '*[^0-9a-f]*'),
  bytes INTEGER NOT NULL CHECK (bytes BETWEEN 1 AND 4194304),
  PRIMARY KEY (case_id, document_id, revision, format, page),
  FOREIGN KEY (case_id, document_id, revision)
    REFERENCES matter_document(case_id, document_id, revision) ON DELETE CASCADE
) STRICT;
CREATE TRIGGER IF NOT EXISTS matter_document_asset_immutable
BEFORE UPDATE ON matter_document_asset BEGIN
  SELECT RAISE(ABORT, 'Create a new publication revision');
END;
CREATE TRIGGER IF NOT EXISTS matter_document_asset_no_replace
BEFORE INSERT ON matter_document_asset
WHEN EXISTS (
  SELECT 1 FROM matter_document_asset
  WHERE case_id=NEW.case_id AND document_id=NEW.document_id AND revision=NEW.revision
    AND format=NEW.format AND page=NEW.page
) BEGIN
  SELECT RAISE(ABORT, 'Publication asset already exists');
END;
COMMIT;
