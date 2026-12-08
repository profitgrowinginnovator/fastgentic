BEGIN;
CREATE TABLE disruption (
    case_id TEXT PRIMARY KEY NOT NULL CHECK(length(case_id) BETWEEN 1 AND 80),
    original_flight TEXT NOT NULL CHECK(original_flight = 'FG101'),
    preference TEXT NOT NULL CHECK(length(preference) BETWEEN 1 AND 500),
    choice TEXT NOT NULL DEFAULT '' CHECK(choice IN ('','train-1840','flight-1930')),
    status TEXT NOT NULL DEFAULT 'awaiting_choice'
);
CREATE TABLE case_history (
    sequence INTEGER PRIMARY KEY,
    case_id TEXT NOT NULL REFERENCES disruption(case_id),
    event TEXT NOT NULL
);
CREATE TRIGGER case_opened AFTER INSERT ON disruption BEGIN
    INSERT INTO case_history(case_id, event) VALUES (NEW.case_id, 'case_opened');
END;
CREATE TRIGGER immutable_request BEFORE INSERT ON disruption
WHEN EXISTS (
    SELECT 1 FROM disruption WHERE case_id = NEW.case_id
    AND (original_flight <> NEW.original_flight OR preference <> NEW.preference)
) BEGIN
    SELECT RAISE(ABORT, 'different request for existing case');
END;
CREATE TRIGGER protect_choice BEFORE UPDATE OF choice ON disruption
WHEN OLD.choice <> '' AND OLD.choice <> NEW.choice BEGIN
    SELECT RAISE(ABORT, 'choice already recorded');
END;
CREATE TRIGGER choice_event AFTER UPDATE OF choice ON disruption
WHEN OLD.choice = '' AND NEW.choice <> '' BEGIN
    INSERT INTO case_history(case_id, event) VALUES (NEW.case_id, 'choice:' || NEW.choice);
END;
PRAGMA user_version = 1;
COMMIT;
