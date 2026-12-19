BEGIN;
-- Issuer-selected terms for one accepted offer. An amendment needs a new revision.
CREATE TABLE clearance_plan (
 tenant TEXT NOT NULL, case_id TEXT NOT NULL, revision INTEGER NOT NULL,
 docx TEXT NOT NULL REFERENCES signature_assignment(task),
 pmd TEXT NOT NULL REFERENCES signature_assignment(task),
 buyer TEXT NOT NULL, seller TEXT NOT NULL, agent TEXT NOT NULL,
 price INTEGER NOT NULL, due_day INTEGER NOT NULL CHECK(date(due_day*86400,'unixepoch') IS NOT NULL),
 PRIMARY KEY(case_id,revision), FOREIGN KEY(case_id,revision) REFERENCES offer(case_id,revision)
) STRICT;
CREATE TRIGGER fixed_plan BEFORE UPDATE ON clearance_plan BEGIN
 SELECT RAISE(ABORT,'Issue new terms for a new offer');
END;
CREATE TRIGGER retain_plan BEFORE DELETE ON clearance_plan BEGIN
 SELECT RAISE(ABORT,'Retain approved terms');
END;
CREATE TABLE clearance_decision (
 tenant TEXT NOT NULL, actor TEXT NOT NULL, case_id TEXT NOT NULL, revision INTEGER NOT NULL,
 event TEXT NOT NULL, evidence TEXT NOT NULL,
 PRIMARY KEY(case_id,revision,event,actor), FOREIGN KEY(case_id,revision) REFERENCES clearance_plan(case_id,revision)
) STRICT;
CREATE VIEW delivered_revision AS
SELECT s.*,r.digest AS delivery,a.digest AS first_signature,b.digest AS second_signature
FROM signature_assignment s
JOIN revision_import i ON i.task=s.task AND i.digest=s.reviewed
JOIN delivery_receipt r ON r.task=s.task
JOIN signature_receipt a ON a.task=s.task AND a.actor=s.author
JOIN signature_receipt b ON b.task=s.task AND b.actor=s.peer
WHERE s.revoked=0 AND s.expires_ms>unixepoch('subsec')*1000;
CREATE VIEW clearance_context AS
SELECT p.*,d.author,d.peer,d.delivery AS response,m.delivery AS approval,
 d.first_signature AS exchange_ref,d.second_signature AS complete_ref,
 m.first_signature AS keys_ref,m.second_signature AS register_ref,
 printf('£%,d.%02d · Completion %s',p.price/100,p.price%100,date(p.due_day*86400,'unixepoch')) AS terms,
 printf('Lender £%,d · Buyer £%,d · Fees £%,d · Redemption £%,d · Proceeds £%,d',
 s.lender/100,s.buyer/100,s.fees/100,s.redemption/100,s.proceeds/100) AS balance
FROM clearance_plan p
JOIN active_deal o USING(case_id,revision)
JOIN delivered_revision d USING(tenant,case_id,revision)
JOIN delivered_revision m USING(tenant,case_id,revision,author,peer)
JOIN settlement s USING(case_id,revision)
JOIN participant b ON b.case_id=p.case_id AND b.role='buyer' AND b.actor=p.buyer
JOIN participant v ON v.case_id=p.case_id AND v.role='seller' AND v.actor=p.seller
WHERE d.task=p.docx AND d.format='docx' AND m.task=p.pmd AND m.format='pmd'
 AND p.price=o.price_pence AND min(s.lender,s.buyer,s.fees,s.redemption,s.proceeds,s.deposit)>=0
 AND s.lender+s.buyer=p.price+s.fees AND s.deposit<=s.buyer-s.fees AND s.redemption+s.proceeds=p.price
 AND (SELECT count(*) FROM matter_assignment a WHERE a.case_id=p.case_id AND a.tenant=p.tenant
      AND a.actor IN(p.buyer,p.seller,p.agent,d.author,d.peer))=5
 AND NOT EXISTS(SELECT 1 FROM payment_hold h WHERE h.case_id=p.case_id AND h.revision=p.revision AND h.verification IS NULL)
 AND NOT EXISTS(SELECT 1 FROM completion_event e WHERE e.case_id=p.case_id AND e.revision=p.revision AND e.event='legal_escalation');
CREATE VIEW clearance_ready AS
WITH candidates AS (
 SELECT c.*,a.actor,
 CASE WHEN a.actor=c.peer THEN 'respond'
      WHEN a.actor IN (c.buyer,c.seller) THEN 'consent'
      WHEN EXISTS(SELECT 1 FROM completion_event e WHERE e.case_id=c.case_id AND e.revision=c.revision AND e.event='exchanged') THEN 'funds'
      ELSE 'clear' END AS action
 FROM clearance_context c JOIN matter_assignment a USING(tenant,case_id)
 WHERE a.actor IN (c.author,c.peer,c.buyer,c.seller)
)
SELECT tenant,actor,case_id,revision,action AS event,
 CASE action WHEN 'respond' THEN response ELSE approval END AS evidence,
 terms || CASE action WHEN 'funds' THEN ' · '||balance WHEN 'consent' THEN ' · Replacement date for conflicting schedules'
 ELSE ' · DOCX and PMD delivered' END AS summary
FROM candidates c
WHERE NOT EXISTS(SELECT 1 FROM clearance_decision x WHERE x.case_id=c.case_id AND x.revision=c.revision AND x.event=c.action AND x.actor=c.actor)
 AND (action='respond' OR EXISTS(SELECT 1 FROM clearance_decision x WHERE x.case_id=c.case_id AND x.revision=c.revision
 AND x.event=CASE action WHEN 'clear' THEN 'respond' WHEN 'consent' THEN 'clear' ELSE 'consent' END));
CREATE TRIGGER clearance_gate BEFORE INSERT ON clearance_decision BEGIN
 SELECT CASE WHEN NOT EXISTS(SELECT 1 FROM clearance_ready r WHERE r.tenant=NEW.tenant AND r.actor=NEW.actor
 AND r.case_id=NEW.case_id AND r.revision=NEW.revision AND r.event=NEW.event AND r.evidence=NEW.evidence)
 THEN RAISE(ABORT,'Clearance changed') END;
END;
CREATE TRIGGER clearance_fact AFTER INSERT ON clearance_decision WHEN NEW.event<>'consent' BEGIN
 INSERT INTO shared_fact VALUES(NEW.case_id,NEW.revision,CASE NEW.event WHEN 'respond' THEN 'seller_legal'
 WHEN 'clear' THEN 'buyer_legal' WHEN 'funds' THEN 'confirmed_funds' END,NEW.evidence);
 UPDATE completion_calendar SET reached=1 WHERE NEW.event='funds' AND case_id=NEW.case_id AND revision=NEW.revision;
 INSERT INTO matter_mandate SELECT tenant,author,case_id,revision,'completed',complete_ref FROM clearance_context
 WHERE NEW.event='funds' AND case_id=NEW.case_id AND revision=NEW.revision;
END;
CREATE TRIGGER agreed_date AFTER INSERT ON clearance_decision WHEN NEW.event='consent' AND
 (SELECT count(*) FROM clearance_decision WHERE case_id=NEW.case_id AND revision=NEW.revision AND event='consent')=2 BEGIN
 INSERT INTO completion_calendar SELECT case_id,revision,due_day,0 FROM clearance_context WHERE case_id=NEW.case_id AND revision=NEW.revision;
 UPDATE participant SET (earliest,latest)=(SELECT due_day,due_day FROM clearance_plan WHERE case_id=NEW.case_id AND revision=NEW.revision)
 WHERE case_id=NEW.case_id;
 INSERT INTO matter_mandate SELECT tenant,author,case_id,revision,'exchanged',exchange_ref FROM clearance_context
 WHERE case_id=NEW.case_id AND revision=NEW.revision;
END;
CREATE TRIGGER current_clearance BEFORE INSERT ON matter_decision
WHEN EXISTS(SELECT 1 FROM clearance_plan WHERE case_id=NEW.case_id AND revision=NEW.revision) BEGIN
 SELECT CASE WHEN NOT EXISTS(SELECT 1 FROM clearance_context c JOIN completion_calendar k USING(case_id,revision,due_day)
 WHERE c.case_id=NEW.case_id AND c.revision=NEW.revision AND c.tenant=NEW.tenant
 AND NEW.actor=CASE NEW.event WHEN 'keys_released' THEN c.agent ELSE c.author END
 AND NEW.evidence=CASE NEW.event WHEN 'exchanged' THEN c.exchange_ref WHEN 'completed' THEN c.complete_ref
 WHEN 'keys_released' THEN c.keys_ref WHEN 'registered' THEN c.register_ref END
 AND (SELECT count(*) FROM clearance_decision x WHERE x.case_id=c.case_id AND x.revision=c.revision AND x.event='consent')=2)
 THEN RAISE(ABORT,'Settlement clearance changed') END;
END;
CREATE TRIGGER next_mandate AFTER INSERT ON completion_event WHEN NEW.event IN ('completed','keys_released') BEGIN
 INSERT INTO matter_mandate SELECT tenant,CASE NEW.event WHEN 'completed' THEN agent ELSE author END,case_id,revision,
 CASE NEW.event WHEN 'completed' THEN 'keys_released' ELSE 'registered' END,
 CASE NEW.event WHEN 'completed' THEN keys_ref ELSE register_ref END
 FROM clearance_context WHERE case_id=NEW.case_id AND revision=NEW.revision;
END;
CREATE TRIGGER enquiry_notice AFTER INSERT ON delivery_receipt BEGIN
 INSERT OR REPLACE INTO matter_notice SELECT tenant,case_id,revision,
 CASE WHEN EXISTS(SELECT 1 FROM clearance_context c WHERE c.case_id=p.case_id AND c.revision=p.revision)
 THEN 'Both signed revisions delivered. The seller’s conveyancer can answer the evidence enquiry.'
 ELSE 'Evidence enquiry open. Waiting for both signed revisions and delivery receipts.' END
 FROM clearance_plan p WHERE NEW.task IN(p.docx,p.pmd);
END;
CREATE TRIGGER decision_notice AFTER INSERT ON clearance_decision BEGIN
 INSERT OR REPLACE INTO matter_notice VALUES(NEW.tenant,NEW.case_id,NEW.revision,
 CASE NEW.event WHEN 'respond' THEN 'Evidence received. The buyer’s conveyancer will review the response.'
 WHEN 'clear' THEN 'Evidence approved. The proposed dates conflict. Both parties must agree to a replacement date.'
 WHEN 'funds' THEN 'Simulated funds confirmed. Awaiting completion.'
 WHEN 'consent' THEN CASE WHEN (SELECT count(*) FROM clearance_decision WHERE case_id=NEW.case_id AND revision=NEW.revision AND event='consent')=2
 THEN 'Both parties authorised exchange. Awaiting the buyer’s conveyancer.'
 ELSE 'One party has agreed. Waiting for the second authorisation.' END END);
END;
CREATE TRIGGER milestone_notice AFTER INSERT ON completion_event WHEN NEW.event IN ('exchanged','completed','keys_released','registered') BEGIN
 INSERT OR REPLACE INTO matter_notice SELECT tenant,case_id,revision,
 CASE NEW.event WHEN 'exchanged' THEN 'Contracts exchanged. Awaiting simulated funds and completion day.'
 WHEN 'completed' THEN 'Sale completed. The estate agent can release the keys.'
 WHEN 'keys_released' THEN 'Keys released. Awaiting simulated registration.'
 ELSE 'Simulated registration has been recorded.' END
 FROM clearance_plan WHERE case_id=NEW.case_id AND revision=NEW.revision;
END;
COMMIT;
