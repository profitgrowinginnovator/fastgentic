SELECT case_id,subject,revision,status,evidence,reason FROM enquiry_history WHERE case_id=?1 AND subject=?2 AND revision=?3+1 AND status='authorised' AND evidence=?4 AND reason=?5
