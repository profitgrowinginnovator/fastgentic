INSERT INTO delivery_receipt(task,acknowledgment,digest)
SELECT task,?7,?8 FROM pending_delivery
 WHERE tenant=?1 AND actor=?2 AND case_id=?3 AND task=?4 AND approval=?5 AND countersignature=?6
