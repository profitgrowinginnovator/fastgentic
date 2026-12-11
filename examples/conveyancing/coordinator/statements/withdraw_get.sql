SELECT case_id,revision,event,evidence FROM completion_event WHERE case_id=?1 AND revision=?2 AND event='withdrawn' AND evidence=?3
