SELECT case_id,revision,kind,evidence FROM shared_fact WHERE case_id=?1 AND revision=?2 AND kind='seller_legal' AND evidence=?3
