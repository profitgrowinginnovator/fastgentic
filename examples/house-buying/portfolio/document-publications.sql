BEGIN;
CREATE TABLE IF NOT EXISTS matter_publication_authority (
  tenant TEXT NOT NULL,
  actor TEXT NOT NULL,
  case_id TEXT NOT NULL,
  PRIMARY KEY (tenant, actor, case_id),
  FOREIGN KEY (tenant, actor, case_id)
    REFERENCES matter_assignment(tenant, actor, case_id) ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS matter_publication_job (
  tenant TEXT NOT NULL,
  actor TEXT NOT NULL,
  case_id TEXT NOT NULL,
  submitter TEXT NOT NULL,
  request_id TEXT NOT NULL,
  pmd_sha256 TEXT NOT NULL,
  document_id TEXT NOT NULL CHECK (length(document_id) BETWEEN 1 AND 96 AND document_id NOT GLOB '*[^a-zA-Z0-9_-]*'),
  revision INTEGER NOT NULL CHECK (revision BETWEEN 1 AND 9007199254740991),
  title TEXT NOT NULL CHECK (length(CAST(title AS BLOB)) BETWEEN 1 AND 120),
  PRIMARY KEY (tenant,actor,case_id,document_id,revision),
  FOREIGN KEY (tenant,actor,case_id)
    REFERENCES matter_publication_authority(tenant,actor,case_id) ON DELETE CASCADE,
  FOREIGN KEY (tenant,submitter,case_id,request_id,pmd_sha256)
    REFERENCES matter_document_submission(tenant,actor,case_id,request_id,pmd_sha256) ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS matter_publication_receipt (
  tenant TEXT NOT NULL,
  actor TEXT NOT NULL,
  submitter TEXT NOT NULL,
  case_id TEXT NOT NULL,
  request_id TEXT NOT NULL,
  document_id TEXT NOT NULL,
  revision INTEGER NOT NULL,
  pmd_sha256 TEXT NOT NULL,
  manifest TEXT NOT NULL,
  PRIMARY KEY (case_id, document_id, revision),
  UNIQUE (tenant, submitter, case_id, request_id, pmd_sha256),
  FOREIGN KEY (case_id, document_id, revision)
    REFERENCES matter_document(case_id, document_id, revision) ON DELETE CASCADE
) STRICT;

-- One named SQL write enters here. SQLite rolls back the document, artifacts,
-- grant and receipt together if any constraint in the trigger fails.
CREATE VIEW IF NOT EXISTS matter_publication_write AS
SELECT tenant, actor, submitter, case_id, request_id, document_id, revision,
       pmd_sha256, NULL AS title, NULL AS body, NULL AS artifacts
FROM matter_publication_receipt WHERE 0;

CREATE TRIGGER IF NOT EXISTS matter_publication_commit
INSTEAD OF INSERT ON matter_publication_write
BEGIN
  SELECT CASE WHEN NOT EXISTS (
    SELECT 1 FROM matter_publication_authority authority
    JOIN matter_assignment assignment USING (tenant,actor,case_id)
    JOIN matter_document_submission submission
      ON submission.tenant=authority.tenant AND submission.case_id=authority.case_id
    WHERE authority.tenant=NEW.tenant AND authority.actor=NEW.actor
      AND authority.case_id=NEW.case_id AND submission.actor=NEW.submitter
      AND submission.request_id=NEW.request_id AND submission.pmd_sha256=NEW.pmd_sha256
  ) THEN RAISE(ABORT, 'Publication authority or submission unavailable') END;

  SELECT CASE WHEN EXISTS (
    SELECT 1 FROM matter_publication_receipt receipt
    JOIN matter_document document USING (case_id,document_id,revision)
    WHERE receipt.tenant=NEW.tenant AND receipt.actor=NEW.actor
      AND receipt.submitter=NEW.submitter AND receipt.case_id=NEW.case_id
      AND receipt.request_id=NEW.request_id AND receipt.document_id=NEW.document_id
      AND receipt.revision=NEW.revision AND receipt.pmd_sha256=NEW.pmd_sha256
      AND receipt.manifest=NEW.artifacts AND document.title=NEW.title AND document.body=NEW.body
  ) THEN RAISE(IGNORE) END;

  SELECT CASE WHEN NEW.revision IS NOT (
    SELECT coalesce(max(revision),0)+1 FROM matter_document
    WHERE case_id=NEW.case_id AND document_id=NEW.document_id
  ) THEN RAISE(ABORT, 'Invalid publication revision') END;

  SELECT CASE WHEN coalesce(length(CAST(NEW.artifacts AS BLOB)),0) NOT BETWEEN 1 AND 8192
    OR json_valid(NEW.artifacts) IS NOT 1
    THEN RAISE(ABORT, 'Invalid rendition manifest') END;
  SELECT CASE WHEN json_type(NEW.artifacts) IS NOT 'array'
    OR json_array_length(NEW.artifacts) NOT BETWEEN 4 AND 27
    THEN RAISE(ABORT, 'Invalid rendition manifest') END;

  INSERT INTO matter_document(case_id,document_id,revision,title,pmd_sha256,body)
  VALUES(NEW.case_id,NEW.document_id,NEW.revision,NEW.title,NEW.pmd_sha256,NEW.body);

  INSERT INTO matter_document_asset(case_id,document_id,revision,format,page,digest,bytes)
  SELECT NEW.case_id,NEW.document_id,NEW.revision,
         json_extract(value,'$.format'),json_extract(value,'$.page'),
         json_extract(value,'$.digest'),json_extract(value,'$.bytes')
  FROM json_each(NEW.artifacts);

  SELECT CASE WHEN NOT EXISTS (
    SELECT 1 FROM matter_document_asset asset
    JOIN matter_document_submission submission
      ON submission.tenant=NEW.tenant AND submission.actor=NEW.submitter
      AND submission.case_id=asset.case_id AND submission.request_id=NEW.request_id
      AND submission.pmd_sha256=asset.digest AND submission.byte_count=asset.bytes
    WHERE asset.case_id=NEW.case_id AND asset.document_id=NEW.document_id
      AND asset.revision=NEW.revision AND asset.format='pmd' AND asset.digest=NEW.pmd_sha256
  ) OR NOT EXISTS (
    SELECT 1 FROM matter_document_asset
    WHERE case_id=NEW.case_id AND document_id=NEW.document_id
      AND revision=NEW.revision AND format='pdf'
  ) OR NOT EXISTS (
    SELECT 1 FROM matter_document_asset
    WHERE case_id=NEW.case_id AND document_id=NEW.document_id
      AND revision=NEW.revision AND format='html'
  ) OR NOT EXISTS (
    SELECT count(*) FROM matter_document_asset
    WHERE case_id=NEW.case_id AND document_id=NEW.document_id
      AND revision=NEW.revision AND format='page'
    HAVING count(*)=max(page) AND count(*)>0
  ) THEN RAISE(ABORT, 'Incomplete or mismatched renditions') END;

  INSERT INTO matter_document_grant(tenant,actor,case_id,document_id,revision)
  VALUES(NEW.tenant,NEW.actor,NEW.case_id,NEW.document_id,NEW.revision);

  INSERT INTO matter_publication_receipt
  VALUES(NEW.tenant,NEW.actor,NEW.submitter,NEW.case_id,NEW.request_id,
         NEW.document_id,NEW.revision,NEW.pmd_sha256,NEW.artifacts);
END;
COMMIT;
