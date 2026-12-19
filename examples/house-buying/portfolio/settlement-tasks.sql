-- The coordinator owns a single case namespace. Only the trusted issuer
-- provisions mandates following verification of the exact handoff.
BEGIN;
CREATE TABLE IF NOT EXISTS matter_mandate (
  tenant TEXT NOT NULL,
  actor TEXT NOT NULL,
  case_id TEXT NOT NULL,
  revision INTEGER NOT NULL,
  event TEXT NOT NULL CHECK(event IN ('exchanged','completed','keys_released','registered')),
  evidence TEXT NOT NULL UNIQUE CHECK(length(evidence)=64 AND evidence NOT GLOB '*[^0-9a-f]*'),
  PRIMARY KEY(case_id,revision,event),
  FOREIGN KEY(tenant,actor,case_id) REFERENCES matter_assignment(tenant,actor,case_id) ON DELETE CASCADE,
  FOREIGN KEY(case_id,revision) REFERENCES offer(case_id,revision)
) STRICT;

-- Keep the decision audit even if a later reassignment removes the mandate.
CREATE TABLE IF NOT EXISTS matter_decision (
  tenant TEXT NOT NULL, actor TEXT NOT NULL, case_id TEXT NOT NULL,
  revision INTEGER NOT NULL, event TEXT NOT NULL, evidence TEXT NOT NULL UNIQUE,
  PRIMARY KEY(case_id,revision,event)
) STRICT;

CREATE VIEW IF NOT EXISTS matter_ready AS
SELECT m.tenant,m.actor,m.case_id,m.revision,m.event,m.evidence
FROM matter_mandate m
JOIN matter_assignment a USING(tenant,actor,case_id)
JOIN active_deal d USING(case_id,revision)
WHERE NOT EXISTS (SELECT 1 FROM completion_event e WHERE e.case_id=m.case_id
  AND e.revision=m.revision AND e.event IN (m.event,'legal_escalation'))
AND NOT EXISTS (SELECT 1 FROM payment_hold h WHERE h.case_id=m.case_id
  AND h.revision=m.revision AND h.verification IS NULL)
AND CASE WHEN m.event IN ('keys_released','registered') THEN
  EXISTS (SELECT 1 FROM completion_event e WHERE e.case_id=m.case_id AND e.revision=m.revision AND e.event='completed')
ELSE
  EXISTS (SELECT 1 FROM settlement s WHERE s.case_id=m.case_id AND s.revision=m.revision
    AND s.lender+s.buyer=d.price_pence+s.fees AND s.deposit<=s.buyer-s.fees
    AND s.redemption+s.proceeds=d.price_pence)
  AND (SELECT count(*) FROM shared_fact f WHERE f.case_id=m.case_id AND f.revision=m.revision
       AND f.kind IN ('buyer_legal','seller_legal'))=2
  AND EXISTS (SELECT 1 FROM completion_calendar c WHERE c.case_id=m.case_id AND c.revision=m.revision
    AND (SELECT count(*) FROM participant p WHERE p.case_id=m.case_id AND c.due_day BETWEEN p.earliest AND p.latest)=2
    AND (m.event='exchanged' OR c.reached=1))
  AND (m.event='exchanged' OR (
    EXISTS (SELECT 1 FROM completion_event e WHERE e.case_id=m.case_id AND e.revision=m.revision AND e.event='exchanged')
    AND EXISTS (SELECT 1 FROM shared_fact f WHERE f.case_id=m.case_id AND f.revision=m.revision AND f.kind='confirmed_funds')
  ))
END;

CREATE TRIGGER IF NOT EXISTS matter_decision_gate
BEFORE INSERT ON matter_decision
BEGIN
  SELECT CASE WHEN NOT EXISTS (
    SELECT 1 FROM matter_ready r WHERE r.tenant=NEW.tenant AND r.actor=NEW.actor
      AND r.case_id=NEW.case_id AND r.revision=NEW.revision AND r.event=NEW.event AND r.evidence=NEW.evidence
  ) THEN RAISE(ABORT,'Settlement authority or readiness changed') END;
END;
CREATE TRIGGER IF NOT EXISTS matter_decision_commit
AFTER INSERT ON matter_decision
BEGIN
  INSERT INTO completion_event(case_id,revision,event,evidence)
    VALUES(NEW.case_id,NEW.revision,NEW.event,NEW.evidence);
END;
CREATE TABLE IF NOT EXISTS matter_notice (
 tenant TEXT NOT NULL,case_id TEXT NOT NULL,revision INTEGER NOT NULL,body TEXT NOT NULL,
 PRIMARY KEY(tenant,case_id,revision),FOREIGN KEY(case_id,revision) REFERENCES offer(case_id,revision)
) STRICT;
COMMIT;
