SELECT case_id,revision,event,evidence FROM completion_event WHERE case_id=?1 AND revision=?2 AND event='legal_escalation' AND evidence=?3
