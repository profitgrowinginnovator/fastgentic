-- Synthetic enrollment only. No signatures, deliveries, consents or completion events.
INSERT INTO participant VALUES
 ('CASE-01','buyer','buyer','demo-buyer','Simulated purchase',20820,20822),
 ('CASE-01','seller','seller','demo-seller','Simulated sale',20825,20827);
INSERT INTO settlement SELECT case_id,revision,50000000,12700000,6250000,200000,20000000,42500000 FROM signature_assignment WHERE task='docx-review-001';
INSERT INTO clearance_plan SELECT 'local',case_id,revision,'docx-review-001','pmd-review-001',
 'buyer','seller','estate_agent',62500000,20830 FROM signature_assignment WHERE task='docx-review-001';
