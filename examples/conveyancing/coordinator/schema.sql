BEGIN;
CREATE TABLE offer (
  id INTEGER PRIMARY KEY,
  case_id TEXT NOT NULL,
  revision INTEGER NOT NULL CHECK(revision > 0),
  price_pence INTEGER NOT NULL CHECK(price_pence > 0),
  status TEXT NOT NULL CHECK(status IN ('accepted','proposed','superseded')),
  UNIQUE(case_id,revision)
) STRICT;
CREATE UNIQUE INDEX active_offer ON offer(case_id) WHERE status='accepted';
CREATE UNIQUE INDEX pending_offer ON offer(case_id) WHERE status='proposed';
CREATE TABLE case_event (
  case_id TEXT NOT NULL, revision INTEGER NOT NULL, event TEXT NOT NULL,
  price_pence INTEGER NOT NULL, PRIMARY KEY(case_id,revision,event)
) STRICT;
CREATE TRIGGER audit_acceptance AFTER UPDATE OF status ON offer
WHEN OLD.status='proposed' AND NEW.status='accepted' BEGIN
  INSERT INTO case_event VALUES(NEW.case_id,NEW.revision,'offer_accepted',NEW.price_pence);
END;
INSERT INTO offer(case_id,revision,price_pence,status) VALUES
 ('FG-CONV-001',1,62500000,'accepted'),('FG-CONV-001',2,61500000,'proposed');
PRAGMA user_version=1;
COMMIT;
