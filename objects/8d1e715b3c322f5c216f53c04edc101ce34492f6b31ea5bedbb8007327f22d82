UPDATE disruption SET choice = ?1, status = CASE ?1
    WHEN 'train-1840' THEN 'choice_recorded'
    WHEN 'flight-1930' THEN 'awaiting_manager'
    END
WHERE case_id = ?2 AND (choice = '' AND status = 'awaiting_choice' OR
    status IN ('rejected','booking_failed') AND choice='flight-1930' AND ?1='train-1840')
AND EXISTS (SELECT 1 FROM case_research r, json_each(r.offers) o WHERE r.case_id=?2 AND json_extract(o.value,'$.option')=?1) AND ?1 IN ('train-1840', 'flight-1930')
