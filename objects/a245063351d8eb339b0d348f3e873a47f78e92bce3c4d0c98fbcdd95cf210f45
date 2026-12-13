SELECT case_id, choice, status FROM disruption
WHERE case_id = ?1 AND choice = ?2 AND (
    (choice='' AND ?3='close' AND status='closed') OR (choice = 'flight-1930' AND ?3 = 'approve' AND status = 'approved')
 OR (choice = 'flight-1930' AND ?3 = 'reject' AND status = 'rejected')
 OR (choice = 'train-1840' AND ?3 = 'within_policy' AND status = 'approved')
)
