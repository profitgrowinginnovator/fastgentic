SELECT changes()=1 AND p.status IS NOT NULL AS recorded,
       CASE WHEN v.decision='decline_price' THEN 'Revised offer declined'
       WHEN p.status='accepted' THEN 'Both parties accepted'
       WHEN v.decision='accept_price' THEN 'Acceptance recorded'
       ELSE 'Decision unavailable' END AS result,
       CASE WHEN v.revision IS NULL THEN '' ELSE printf('£%,d.%02d',v.price_pence/100,v.price_pence%100) END AS amount
FROM (SELECT 1) LEFT JOIN matter_offer_decision v ON changes()=1
 AND v.tenant=?1 AND v.actor=?2 AND v.case_id=?3 AND v.revision=?4 AND v.price_pence=?5
 AND v.perspective=?6 AND v.decision=?7
LEFT JOIN offer p ON p.case_id=v.case_id AND p.revision=v.revision AND p.price_pence=v.price_pence
