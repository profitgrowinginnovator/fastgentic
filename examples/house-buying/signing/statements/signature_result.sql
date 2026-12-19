SELECT changes()=1 AS recorded, CASE WHEN changes()<>1 THEN 'Signing request expired'
 WHEN ?1 THEN 'Countersignature recorded' ELSE 'Signature recorded' END AS decision,
 changes()=1 AND ?1 AND EXISTS(SELECT 1 FROM signature_dispatch WHERE task=?2) AS dispatch
