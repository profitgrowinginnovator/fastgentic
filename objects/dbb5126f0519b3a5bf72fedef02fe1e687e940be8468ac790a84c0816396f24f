INSERT INTO matter_offer_decision(tenant,actor,case_id,revision,price_pence,perspective,decision)
SELECT tenant,actor,case_id,revision,price_pence,perspective,?7 FROM matter_price_review
WHERE tenant=?1 AND actor=?2 AND case_id=?3 AND revision=?4 AND price_pence=?5 AND perspective=?6
