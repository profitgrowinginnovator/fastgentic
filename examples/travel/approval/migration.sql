BEGIN;
CREATE TRIGGER decision_event AFTER UPDATE OF status ON disruption
WHEN NEW.status IN ('approved','rejected') AND NEW.status <> OLD.status BEGIN
    INSERT INTO case_history(case_id, event) VALUES (NEW.case_id, 'decision:' || NEW.status);
END;
CREATE TABLE case_research (
    case_id TEXT PRIMARY KEY REFERENCES disruption(case_id), offers TEXT NOT NULL,
    policy TEXT NOT NULL, recommendation TEXT NOT NULL, explanation TEXT NOT NULL
);
CREATE TABLE case_booking (
    case_id TEXT PRIMARY KEY REFERENCES disruption(case_id), booking_status TEXT NOT NULL,
    reference TEXT NOT NULL
);
CREATE TRIGGER research_logged AFTER INSERT ON case_research BEGIN
    INSERT INTO case_history(case_id,event) VALUES (NEW.case_id,'research_completed');
END;
CREATE TRIGGER booking_logged AFTER INSERT ON case_booking BEGIN
    UPDATE disruption SET status=NEW.booking_status WHERE case_id=NEW.case_id;
    INSERT INTO case_history(case_id,event) VALUES (NEW.case_id,NEW.booking_status);
END;
COMMIT;
