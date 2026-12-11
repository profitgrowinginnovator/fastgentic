SELECT case_id,revision,price_pence FROM offer WHERE case_id=?1 AND revision=?2 AND price_pence=?3 AND status='proposed'
 AND NOT EXISTS(SELECT 1 FROM completion_event ce WHERE ce.case_id=?1 AND ce.event IN ('withdrawn','exchanged'))
