SELECT CASE WHEN s.actor=s.author THEN json_object('case_id',?3,'task',task,'subject',subject) ELSE '' END AS sign_task,
 CASE WHEN s.actor=s.peer THEN json_object('case_id',?3,'task',task,'subject',subject) ELSE '' END AS counter_task,
 coalesce(printf('%s · %s · Revision %d · Original %s · Reviewed %s',upper(format),purpose,revision,original,reviewed),'') AS summary,
 EXISTS(SELECT 1 FROM revision_import i WHERE i.task=s.task AND i.digest=s.reviewed) AS imported
FROM (SELECT 1) LEFT JOIN signature_due s ON s.tenant=?1 AND s.actor=?2 AND s.case_id=?3
ORDER BY s.expires_ms,s.task LIMIT 1
