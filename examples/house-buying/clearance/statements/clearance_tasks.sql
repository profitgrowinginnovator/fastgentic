SELECT CASE event WHEN 'respond' THEN payload ELSE '' END AS respond_task,
 CASE event WHEN 'clear' THEN payload ELSE '' END AS clear_task,
 CASE event WHEN 'consent' THEN payload ELSE '' END AS consent_task,
 CASE event WHEN 'funds' THEN payload ELSE '' END AS funds_task,
 coalesce(summary,'') AS summary
FROM (SELECT 1) LEFT JOIN (
 SELECT event,summary,json_object('case_id',case_id,'revision',revision,'evidence',evidence) AS payload
 FROM clearance_ready WHERE tenant=?1 AND actor=?2 AND case_id=?3
) ON 1
