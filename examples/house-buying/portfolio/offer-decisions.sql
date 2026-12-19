-- The existing coordinator receives proposed offers. This ledger records
-- each party's authenticated instruction on the exact revision and price.
BEGIN;
CREATE TABLE IF NOT EXISTS matter_offer_decision (
  tenant TEXT NOT NULL, actor TEXT NOT NULL, case_id TEXT NOT NULL,
  revision INTEGER NOT NULL, price_pence INTEGER NOT NULL,
  perspective TEXT NOT NULL CHECK(perspective IN ('buyer','seller')),
  decision TEXT NOT NULL CHECK(decision IN ('accept_price','decline_price')),
  PRIMARY KEY(case_id,revision,perspective),
  UNIQUE(case_id,revision,actor),
  FOREIGN KEY(case_id,revision) REFERENCES offer(case_id,revision)
) STRICT;

CREATE VIEW IF NOT EXISTS matter_price_review AS
SELECT e.tenant,e.actor,e.perspective,p.case_id,p.revision,p.price_pence
FROM matter_workspace_entry e
JOIN matter_assignment a USING(tenant,actor,case_id)
JOIN participant i ON i.case_id=e.case_id AND i.actor=e.actor AND i.role=e.perspective
JOIN offer p ON p.case_id=e.case_id AND p.status='proposed'
JOIN offer previous ON previous.case_id=p.case_id AND previous.status='accepted'
WHERE p.revision>previous.revision AND p.price_pence<>previous.price_pence
AND NOT EXISTS (SELECT 1 FROM completion_event ce WHERE ce.case_id=p.case_id AND ce.event IN ('exchanged','withdrawn'))
AND NOT EXISTS (SELECT 1 FROM payment_hold h WHERE h.case_id=p.case_id AND h.verification IS NULL)
AND NOT EXISTS (
  SELECT 1 FROM matter_offer_decision prior WHERE prior.case_id=p.case_id AND prior.revision=p.revision
    AND NOT EXISTS (
      SELECT 1 FROM matter_workspace_entry current
      JOIN matter_assignment active USING(tenant,actor,case_id)
      JOIN participant party ON party.case_id=current.case_id AND party.actor=current.actor AND party.role=current.perspective
      WHERE current.tenant=prior.tenant AND current.actor=prior.actor AND current.case_id=prior.case_id AND current.perspective=prior.perspective
    )
)
AND NOT EXISTS (SELECT 1 FROM matter_offer_decision v WHERE v.case_id=p.case_id AND v.revision=p.revision
    AND (v.perspective=e.perspective OR v.actor=e.actor OR v.tenant<>e.tenant OR v.price_pence<>p.price_pence));

CREATE TRIGGER IF NOT EXISTS matter_offer_gate BEFORE INSERT ON matter_offer_decision BEGIN
  SELECT CASE WHEN NOT EXISTS (SELECT 1 FROM matter_price_review r
    WHERE r.tenant=NEW.tenant AND r.actor=NEW.actor AND r.case_id=NEW.case_id AND r.perspective=NEW.perspective
    AND r.revision=NEW.revision AND r.price_pence=NEW.price_pence)
  THEN RAISE(ABORT,'Offer or participant changed') END;
END;

CREATE TRIGGER IF NOT EXISTS matter_offer_decline AFTER INSERT ON matter_offer_decision
WHEN NEW.decision='decline_price' BEGIN
  UPDATE offer SET status='superseded' WHERE case_id=NEW.case_id AND revision=NEW.revision AND status='proposed';
  INSERT INTO case_event VALUES(NEW.case_id,NEW.revision,'offer_declined',NEW.price_pence);
END;

CREATE TRIGGER IF NOT EXISTS matter_offer_agree AFTER INSERT ON matter_offer_decision
WHEN NEW.decision='accept_price' AND (
  SELECT count(*) FROM matter_offer_decision v
  JOIN matter_workspace_entry e USING(tenant,actor,case_id,perspective)
  JOIN matter_assignment a USING(tenant,actor,case_id)
  JOIN participant i ON i.case_id=v.case_id AND i.role=v.perspective AND i.actor=v.actor
  WHERE v.tenant=NEW.tenant AND v.case_id=NEW.case_id AND v.revision=NEW.revision
    AND v.price_pence=NEW.price_pence AND v.decision='accept_price'
)=2 BEGIN
  UPDATE offer SET status='superseded' WHERE case_id=NEW.case_id AND status='accepted';
  UPDATE offer SET status='accepted' WHERE case_id=NEW.case_id AND revision=NEW.revision AND status='proposed';
END;
COMMIT;
