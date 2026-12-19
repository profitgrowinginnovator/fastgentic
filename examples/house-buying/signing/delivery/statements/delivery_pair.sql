SELECT tenant,actor,approval,countersignature FROM pending_delivery
 WHERE tenant=?1 AND actor=?2 AND case_id=?3 AND task=?4
