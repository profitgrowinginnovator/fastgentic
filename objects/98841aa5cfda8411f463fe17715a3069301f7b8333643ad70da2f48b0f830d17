UPDATE offer SET status='accepted' WHERE case_id=?1 AND revision=?2 AND price_pence=?3 AND status='proposed'
AND EXISTS(SELECT 1 FROM offer a WHERE a.case_id=?1 AND a.revision=?2-1 AND a.status='superseded')
 AND NOT EXISTS(SELECT 1 FROM completion_event ce WHERE ce.case_id=?1 AND ce.event IN ('withdrawn','exchanged'))
