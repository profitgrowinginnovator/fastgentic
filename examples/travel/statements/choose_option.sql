UPDATE disruption SET choice = ?1, status = CASE ?1
    WHEN 'train-1840' THEN 'choice_recorded'
    WHEN 'flight-1930' THEN 'awaiting_manager'
    END
WHERE case_id = ?2 AND choice = '' AND ?1 IN ('train-1840', 'flight-1930')
