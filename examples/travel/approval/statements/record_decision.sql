UPDATE disruption SET status = CASE ?1
    WHEN 'approve' THEN 'approved'
    WHEN 'within_policy' THEN 'approved'
    WHEN 'reject' THEN 'rejected'
END
WHERE case_id = ?2 AND choice = ?3 AND (
    (status = 'awaiting_manager' AND choice = 'flight-1930' AND ?1 IN ('approve','reject'))
 OR (status = 'choice_recorded' AND choice = 'train-1840' AND ?1 = 'within_policy')
)
