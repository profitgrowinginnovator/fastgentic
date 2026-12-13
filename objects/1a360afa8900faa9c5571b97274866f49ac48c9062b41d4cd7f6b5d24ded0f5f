INSERT INTO question(case_id,subject,revision,status,question_text,review_task,deadline)
SELECT case_id,?2,1,'open',?3,?4,?5 FROM assignment
WHERE case_id=?1 AND length(?2) BETWEEN 1 AND 80 AND length(trim(?3)) BETWEEN 1 AND 512 AND length(?4) BETWEEN 1 AND 128 AND ?5>0
ON CONFLICT DO NOTHING
