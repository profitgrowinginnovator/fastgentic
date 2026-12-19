BEGIN;
CREATE TABLE IF NOT EXISTS delivery_receipt(
 task TEXT PRIMARY KEY REFERENCES signature_assignment(task),
 acknowledgment TEXT NOT NULL CHECK(json_valid(acknowledgment) AND length(acknowledgment) BETWEEN 1 AND 4096),
 digest TEXT NOT NULL UNIQUE CHECK(length(digest)=64 AND digest NOT GLOB '*[^a-f0-9]*')
) STRICT;
-- The countersignature row itself is the durable enqueue. Only the approved
-- pair is visible and the sender must retain current access to the matter.
CREATE VIEW IF NOT EXISTS pending_delivery AS
SELECT s.tenant,s.peer AS actor,s.task,s.case_id,first.proof AS approval,second.proof AS countersignature
FROM signature_assignment s
JOIN signature_receipt first ON s.task=first.task AND first.actor=s.author
JOIN signature_receipt second ON s.task=second.task AND second.actor=s.peer
JOIN revision_import i ON i.task=s.task AND i.digest=s.reviewed
JOIN active_deal d ON d.case_id=s.case_id AND d.revision=s.revision
JOIN matter_assignment a ON a.tenant=s.tenant AND a.actor=s.author AND a.case_id=s.case_id
JOIN matter_assignment b ON b.tenant=s.tenant AND b.actor=s.peer AND b.case_id=s.case_id
WHERE s.revoked=0 AND s.expires_ms>unixepoch('subsec')*1000
 AND NOT EXISTS(SELECT 1 FROM delivery_receipt r WHERE r.task=s.task)
 AND NOT EXISTS(SELECT 1 FROM completion_event e WHERE e.case_id=s.case_id AND e.event IN ('exchanged','withdrawn'))
 AND NOT EXISTS(SELECT 1 FROM payment_hold h WHERE h.case_id=s.case_id AND h.verification IS NULL);
COMMIT;
