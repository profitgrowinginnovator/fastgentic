BEGIN;
CREATE TABLE IF NOT EXISTS funding_assignment (
 tenant TEXT NOT NULL, actor TEXT NOT NULL, submitter TEXT NOT NULL,
 case_id TEXT NOT NULL, revision INTEGER NOT NULL, source TEXT NOT NULL,
 amount_pence INTEGER NOT NULL CHECK(amount_pence BETWEEN 0 AND 100000000000),
 evidence TEXT NOT NULL CHECK(length(evidence)=64 AND evidence NOT GLOB '*[^0-9a-f]*'),
 PRIMARY KEY(case_id,revision,source),
 UNIQUE(tenant,case_id,revision,evidence),
 CHECK(actor<>submitter),
 FOREIGN KEY(case_id,revision,source) REFERENCES funding_evidence(case_id,revision,source)
) STRICT;
DROP VIEW IF EXISTS funding_due;
CREATE VIEW funding_due AS
SELECT a.* FROM funding_assignment a
JOIN funding_evidence f USING(case_id,revision,source,amount_pence)
JOIN offer o USING(case_id,revision)
WHERE o.status='accepted' AND f.evidence IS NULL
AND NOT EXISTS(SELECT 1 FROM offer p WHERE p.case_id=o.case_id AND p.status='proposed')
AND (a.source<>'gift' OR a.amount_pence=0 OR EXISTS (
 SELECT 1 FROM review_requirement q JOIN review_clearance c
 ON c.case_id=q.case_id AND c.finding=q.finding AND c.version=q.version AND c.digest=q.digest
 WHERE q.case_id=a.case_id AND c.offer_revision=a.revision AND q.finding='gifted_deposit' AND q.digest=a.evidence
 AND length(c.attestation)=64 AND c.attestation NOT GLOB '*[^0-9a-f]*'
));
CREATE TABLE IF NOT EXISTS funding_decision (
 tenant TEXT NOT NULL,actor TEXT NOT NULL,case_id TEXT NOT NULL,revision INTEGER NOT NULL,
 source TEXT NOT NULL,amount_pence INTEGER NOT NULL,evidence TEXT NOT NULL,
 PRIMARY KEY(case_id,revision,source)
) STRICT;
CREATE TRIGGER IF NOT EXISTS funding_commit AFTER INSERT ON funding_decision BEGIN
 UPDATE funding_evidence SET evidence=NEW.evidence WHERE case_id=NEW.case_id AND revision=NEW.revision
 AND source=NEW.source AND amount_pence=NEW.amount_pence AND evidence IS NULL
 AND EXISTS(SELECT 1 FROM funding_due a WHERE a.tenant=NEW.tenant AND a.actor=NEW.actor
 AND a.case_id=NEW.case_id AND a.revision=NEW.revision AND a.source=NEW.source
 AND a.amount_pence=NEW.amount_pence AND a.evidence=NEW.evidence);
 SELECT CASE WHEN changes()<>1 THEN RAISE(ABORT,'Stale funding evidence') END;
END;
COMMIT;
