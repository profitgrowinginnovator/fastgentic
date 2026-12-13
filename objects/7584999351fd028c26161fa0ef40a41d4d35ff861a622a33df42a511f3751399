UPDATE offer AS a SET status='superseded' WHERE a.case_id=?1 AND status='accepted'
AND revision=?2-1 AND EXISTS(SELECT 1 FROM offer p WHERE p.case_id=a.case_id AND p.revision=?2 AND p.price_pence=?3 AND p.status='proposed')
 AND NOT EXISTS(SELECT 1 FROM completion_event ce WHERE ce.case_id=?1 AND ce.event IN ('withdrawn','exchanged'))
