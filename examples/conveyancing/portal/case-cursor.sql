-- Only shared milestones advance this cursor. Task contents, AML checks and private firm records stay private.
CREATE TABLE public_case_revision(case_id TEXT PRIMARY KEY, sequence INTEGER NOT NULL) STRICT;
CREATE TRIGGER public_sale AFTER INSERT ON sale BEGIN
  INSERT INTO public_case_revision VALUES (NEW.case_id,1);
END;
CREATE TRIGGER public_instruction AFTER INSERT ON participant BEGIN
  UPDATE public_case_revision SET sequence=sequence+1 WHERE case_id=NEW.case_id;
END;
CREATE TRIGGER public_price AFTER INSERT ON case_event WHEN NEW.event='offer_accepted' BEGIN
  UPDATE public_case_revision SET sequence=sequence+1 WHERE case_id=NEW.case_id;
END;
CREATE TRIGGER public_proposal AFTER INSERT ON date_proposal BEGIN
  UPDATE public_case_revision SET sequence=sequence+1 WHERE case_id=NEW.case_id;
END;
CREATE TRIGGER public_milestone AFTER INSERT ON completion_event
WHEN NEW.event IN ('exchanged','withdrawn','completed','registered','keys_released') BEGIN
  UPDATE public_case_revision SET sequence=sequence+1 WHERE case_id=NEW.case_id;
END;
