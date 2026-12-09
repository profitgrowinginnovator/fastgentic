DROP TRIGGER protect_choice;
DROP TRIGGER choice_event;
DROP TRIGGER decision_event;
DROP TRIGGER booking_logged;
CREATE TRIGGER itinerary_change AFTER UPDATE ON disruption
WHEN NEW.status<>OLD.status OR NEW.choice<>OLD.choice BEGIN
 INSERT INTO case_history(case_id,event) VALUES (NEW.case_id,NEW.status||':'||NEW.choice);
END;
CREATE TRIGGER centre_book AFTER INSERT ON case_booking BEGIN
 UPDATE disruption SET status=NEW.booking_status WHERE case_id=NEW.case_id;
END;
CREATE TRIGGER centre_rebook AFTER UPDATE ON case_booking BEGIN
 UPDATE disruption SET status=NEW.booking_status WHERE case_id=NEW.case_id;
END;
