-- Use the same eligibility predicate for the public indicator and the exchange command.
CREATE VIEW exchange_ready AS
SELECT d.case_id,d.revision FROM active_deal d
WHERE (SELECT count(*) FROM shared_fact f
       WHERE f.case_id=d.case_id AND f.revision=d.revision AND f.kind IN ('buyer_legal','seller_legal'))=2
  AND EXISTS(SELECT 1 FROM settlement s WHERE s.case_id=d.case_id AND s.revision=d.revision)
  AND EXISTS(SELECT 1 FROM completion_calendar c WHERE c.case_id=d.case_id AND c.revision=d.revision)
  AND (SELECT count(*) FROM participant p WHERE p.case_id=d.case_id)=2;
CREATE TRIGGER public_authorities AFTER INSERT ON shared_fact
WHEN NEW.kind IN ('buyer_legal','seller_legal') AND EXISTS(SELECT 1 FROM exchange_ready WHERE case_id=NEW.case_id AND revision=NEW.revision)
BEGIN UPDATE public_case_revision SET sequence=sequence+1 WHERE case_id=NEW.case_id; END;
CREATE TRIGGER public_ready_ledger AFTER INSERT ON settlement
WHEN EXISTS(SELECT 1 FROM exchange_ready WHERE case_id=NEW.case_id AND revision=NEW.revision)
BEGIN UPDATE public_case_revision SET sequence=sequence+1 WHERE case_id=NEW.case_id; END;
CREATE TRIGGER public_ready_calendar AFTER INSERT ON completion_calendar
WHEN EXISTS(SELECT 1 FROM exchange_ready WHERE case_id=NEW.case_id AND revision=NEW.revision)
BEGIN UPDATE public_case_revision SET sequence=sequence+1 WHERE case_id=NEW.case_id; END;
CREATE TRIGGER public_pending_price AFTER INSERT ON offer WHEN NEW.status='proposed'
BEGIN UPDATE public_case_revision SET sequence=sequence+1 WHERE case_id=NEW.case_id; END;
