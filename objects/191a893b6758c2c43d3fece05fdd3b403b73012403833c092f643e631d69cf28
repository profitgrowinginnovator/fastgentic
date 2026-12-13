UPDATE disruption SET status = CASE ?1
    WHEN 'approve' THEN 'approved'
    WHEN 'within_policy' THEN 'approved'
    WHEN 'reject' THEN 'rejected' WHEN 'close' THEN 'closed'
END
WHERE case_id = ?2 AND choice = ?3 AND (
    (?1='close' AND choice='' AND status='awaiting_choice' AND EXISTS (SELECT 1 FROM case_research r WHERE r.case_id=?2 AND r.offers='[]')) OR (status = 'awaiting_manager' AND choice = 'flight-1930' AND ?1 IN ('approve','reject'))
 OR (status = 'choice_recorded' AND choice = 'train-1840' AND ?1 = 'within_policy')
)
