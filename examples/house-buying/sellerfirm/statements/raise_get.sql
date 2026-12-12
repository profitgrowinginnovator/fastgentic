SELECT case_id,subject,question_text,review_task,deadline,revision FROM question
WHERE case_id=?1 AND subject=?2 AND question_text=?3 AND review_task=?4 AND deadline=?5
