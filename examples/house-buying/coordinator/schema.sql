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
CREATE TABLE sale (
 case_id TEXT PRIMARY KEY, title TEXT NOT NULL, address TEXT NOT NULL,
 price_pence INTEGER NOT NULL CHECK(price_pence BETWEEN 1 AND 100000000000)
) STRICT;
CREATE TRIGGER initial_offer AFTER INSERT ON sale BEGIN
 INSERT INTO offer(case_id,revision,price_pence,status) VALUES(NEW.case_id,1,NEW.price_pence,'accepted');
END;
CREATE TABLE participant (
 case_id TEXT NOT NULL, role TEXT NOT NULL CHECK(role IN ('buyer','seller')), actor TEXT NOT NULL,
 fingerprint TEXT NOT NULL, instruction TEXT NOT NULL, earliest INTEGER NOT NULL, latest INTEGER NOT NULL,
 PRIMARY KEY(case_id,role), UNIQUE(case_id,actor), UNIQUE(case_id,fingerprint)
) STRICT;
-- This ledger stores shared attestations only. Private firm dossiers stay with each firm.
CREATE TABLE shared_fact (
 case_id TEXT NOT NULL, revision INTEGER NOT NULL, kind TEXT NOT NULL,
 evidence TEXT NOT NULL CHECK(length(evidence)=64 AND evidence NOT GLOB '*[^0-9a-f]*'),
 PRIMARY KEY(case_id,revision,kind)
) STRICT;
CREATE TABLE completion_event (
 case_id TEXT NOT NULL, revision INTEGER NOT NULL, event TEXT NOT NULL,
 evidence TEXT NOT NULL CHECK(length(evidence)=64 AND evidence NOT GLOB '*[^0-9a-f]*'),
 PRIMARY KEY(case_id,revision,event)
) STRICT;
CREATE TABLE settlement (
 case_id TEXT NOT NULL, revision INTEGER NOT NULL, lender INTEGER NOT NULL, buyer INTEGER NOT NULL,
 deposit INTEGER NOT NULL, fees INTEGER NOT NULL, redemption INTEGER NOT NULL, proceeds INTEGER NOT NULL,
 PRIMARY KEY(case_id,revision)
) STRICT;
CREATE VIEW active_deal AS SELECT o.* FROM offer o
 WHERE o.status='accepted' AND NOT EXISTS(SELECT 1 FROM offer pending WHERE pending.case_id=o.case_id AND pending.status='proposed')
 AND NOT EXISTS(SELECT 1 FROM completion_event e WHERE e.case_id=o.case_id AND e.event='withdrawn');
CREATE TRIGGER lock_offer AFTER INSERT ON offer WHEN NEW.status='proposed' AND
 EXISTS(SELECT 1 FROM completion_event WHERE case_id=NEW.case_id AND event IN ('exchanged','withdrawn'))
 BEGIN SELECT RAISE(ABORT,'offer locked'); END;
CREATE TABLE payment_hold (
 case_id TEXT NOT NULL, revision INTEGER NOT NULL, alert TEXT NOT NULL, verification TEXT,
 PRIMARY KEY(case_id,revision,alert)
) STRICT;
CREATE TABLE completion_calendar (
 case_id TEXT NOT NULL, revision INTEGER NOT NULL, due_day INTEGER NOT NULL, reached INTEGER NOT NULL DEFAULT 0,
 PRIMARY KEY(case_id,revision)
) STRICT;
-- Use the same eligibility predicate for the public indicator and the exchange command.
CREATE VIEW exchange_ready AS
SELECT d.case_id,d.revision FROM active_deal d
WHERE (SELECT count(*) FROM shared_fact f
       WHERE f.case_id=d.case_id AND f.revision=d.revision AND f.kind IN ('buyer_legal','seller_legal'))=2
  AND EXISTS(SELECT 1 FROM settlement s WHERE s.case_id=d.case_id AND s.revision=d.revision)
  AND EXISTS(SELECT 1 FROM completion_calendar c WHERE c.case_id=d.case_id AND c.revision=d.revision)
  AND (SELECT count(*) FROM participant p WHERE p.case_id=d.case_id)=2;
PRAGMA user_version=1;
COMMIT;
