SELECT case_id,revision,due_day FROM completion_calendar WHERE case_id=?1 AND revision=?2 AND reached=1 AND due_day<=?3
