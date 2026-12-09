INSERT INTO artifact(case_id,digest,document,version) SELECT ?1,?2,?3,?4 WHERE EXISTS(SELECT 1 FROM question WHERE case_id=?1) ON CONFLICT DO NOTHING
