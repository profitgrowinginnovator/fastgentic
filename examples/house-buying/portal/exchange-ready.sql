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
