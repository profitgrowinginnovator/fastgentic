SELECT case_id,revision,kind,evidence FROM shared_fact WHERE case_id=?1 AND revision=?2 AND kind='confirmed_funds' AND evidence=?3
