SELECT o.case_id,o.revision,o.price_pence,
 CASE WHEN EXISTS(SELECT 1 FROM completion_event WHERE case_id=o.case_id AND event='registered') THEN 'registered'
 WHEN EXISTS(SELECT 1 FROM completion_event WHERE case_id=o.case_id AND event='withdrawn') THEN 'withdrawn'
 WHEN EXISTS(SELECT 1 FROM completion_event WHERE case_id=o.case_id AND event='completed') THEN 'completed'
 WHEN EXISTS(SELECT 1 FROM completion_event WHERE case_id=o.case_id AND event='exchanged') THEN 'exchanged' ELSE 'pre_exchange' END AS stage,
 (SELECT count(*) FROM participant WHERE case_id=o.case_id) AS instructed,
 EXISTS(SELECT 1 FROM completion_event k WHERE k.case_id=o.case_id AND k.revision=o.revision AND k.event='keys_released') AS keys_released,
 (SELECT sequence FROM public_case_revision WHERE case_id=o.case_id) AS sequence,
 EXISTS(SELECT 1 FROM exchange_ready r WHERE r.case_id=o.case_id AND r.revision=o.revision) AS exchange_ready
 FROM offer o WHERE o.case_id=?1 AND status='accepted'
 AND o.case_id='FG-CONV-001'
