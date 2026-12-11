UPDATE question SET revision=revision+1,status='answered',evidence=?4,reason=?5
WHERE case_id=?1 AND subject=?2 AND revision=?3 AND status='open' AND length(trim(?5)) BETWEEN 1 AND 512
 AND EXISTS(SELECT 1 FROM artifact WHERE case_id=?1 AND digest=?4 AND document=?2 AND version=(SELECT max(version) FROM artifact WHERE case_id=?1 AND document=?2))
