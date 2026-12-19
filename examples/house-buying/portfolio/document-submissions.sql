BEGIN;
CREATE TABLE IF NOT EXISTS matter_document_request (
  tenant TEXT NOT NULL,
  actor TEXT NOT NULL,
  case_id TEXT NOT NULL,
  request_id TEXT NOT NULL CHECK (length(request_id) BETWEEN 1 AND 128),
  is_open INTEGER NOT NULL DEFAULT 1 CHECK (is_open IN (0,1)),
  PRIMARY KEY (tenant, actor, case_id, request_id),
  FOREIGN KEY (tenant, actor, case_id)
    REFERENCES matter_assignment(tenant, actor, case_id) ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS matter_document_submission (
  tenant TEXT NOT NULL,
  actor TEXT NOT NULL,
  case_id TEXT NOT NULL,
  request_id TEXT NOT NULL,
  pmd_sha256 TEXT NOT NULL CHECK (length(pmd_sha256)=64 AND pmd_sha256 NOT GLOB '*[^0-9a-f]*'),
  byte_count INTEGER NOT NULL CHECK (byte_count BETWEEN 1 AND 262144),
  PRIMARY KEY (tenant, actor, case_id, request_id, pmd_sha256),
  FOREIGN KEY (tenant, actor, case_id, request_id)
    REFERENCES matter_document_request(tenant, actor, case_id, request_id) ON DELETE CASCADE
) STRICT;
COMMIT;
