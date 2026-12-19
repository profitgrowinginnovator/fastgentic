BEGIN;
CREATE TABLE IF NOT EXISTS signature_assignment (
 task TEXT PRIMARY KEY, tenant TEXT NOT NULL,case_id TEXT NOT NULL, revision INTEGER NOT NULL,
 author TEXT NOT NULL, peer TEXT NOT NULL, purpose TEXT NOT NULL, format TEXT NOT NULL CHECK(format IN ('docx','pmd')),
 original TEXT NOT NULL, reviewed TEXT NOT NULL, expires_ms INTEGER NOT NULL,
 revoked INTEGER NOT NULL DEFAULT 0 CHECK(revoked IN (0,1)),
 CHECK(author<>peer AND original<>reviewed),
 CHECK(length(original)=64 AND original NOT GLOB '*[^a-f0-9]*'),
 CHECK(length(reviewed)=64 AND reviewed NOT GLOB '*[^a-f0-9]*'),
 FOREIGN KEY(case_id,revision) REFERENCES offer(case_id,revision)
) STRICT;
-- Explicit opt-in. Existing assignments remain offline unless enrolled.
CREATE TABLE IF NOT EXISTS signature_dispatch (
 task TEXT PRIMARY KEY REFERENCES signature_assignment(task)
) STRICT;
CREATE TRIGGER IF NOT EXISTS immutable_signature_assignment BEFORE UPDATE ON signature_assignment
WHEN NEW.task<>OLD.task OR NEW.tenant<>OLD.tenant OR NEW.case_id<>OLD.case_id
 OR NEW.revision<>OLD.revision OR NEW.author<>OLD.author OR NEW.peer<>OLD.peer
 OR NEW.format<>OLD.format OR NEW.purpose<>OLD.purpose OR NEW.original<>OLD.original OR NEW.reviewed<>OLD.reviewed
 OR NEW.expires_ms<>OLD.expires_ms OR NEW.revoked<OLD.revoked
BEGIN SELECT RAISE(ABORT,'Replace the signing assignment'); END;
CREATE TABLE IF NOT EXISTS revision_import (
 task TEXT PRIMARY KEY REFERENCES signature_assignment(task),
 digest TEXT NOT NULL CHECK(length(digest)=64 AND digest NOT GLOB '*[^a-f0-9]*'),
 byte_count INTEGER NOT NULL CHECK(byte_count BETWEEN 1 AND 262144)
) STRICT;
CREATE TABLE IF NOT EXISTS signature_receipt (
 task TEXT NOT NULL REFERENCES signature_assignment(task), actor TEXT NOT NULL,
 proof TEXT NOT NULL CHECK(length(proof) BETWEEN 1 AND 4096 AND json_valid(proof)),
 digest TEXT NOT NULL UNIQUE CHECK(length(digest)=64 AND digest NOT GLOB '*[^a-f0-9]*'),
 PRIMARY KEY(task,actor)
) STRICT;
CREATE VIEW IF NOT EXISTS signature_due AS
SELECT s.*,CASE WHEN p.task IS NULL THEN s.author ELSE s.peer END AS actor,
 coalesce(p.proof,'') AS prior,
 json_object('task',s.task,'resource',s.case_id,'revision',s.revision,'original',s.original,'reviewed',s.reviewed,'purpose',s.purpose,'format',s.format) AS subject
FROM signature_assignment s
JOIN active_deal d USING(case_id,revision)
JOIN matter_assignment a ON a.tenant=s.tenant AND a.case_id=s.case_id AND a.actor=s.author
JOIN matter_assignment b ON b.tenant=s.tenant AND b.case_id=s.case_id AND b.actor=s.peer
LEFT JOIN signature_receipt p ON p.task=s.task AND p.actor=s.author
WHERE s.revoked=0 AND s.expires_ms>unixepoch('subsec')*1000
 AND NOT EXISTS(SELECT 1 FROM signature_receipt r WHERE r.task=s.task AND r.actor=s.peer)
 AND NOT EXISTS(SELECT 1 FROM completion_event e WHERE e.case_id=s.case_id AND e.event IN ('exchanged','withdrawn'))
 AND NOT EXISTS(SELECT 1 FROM payment_hold h WHERE h.case_id=s.case_id AND h.verification IS NULL);
COMMIT;
