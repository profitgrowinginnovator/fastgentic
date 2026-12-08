SELECT case_id, original_flight, preference, choice, status FROM disruption
WHERE case_id = ? AND choice = ?
