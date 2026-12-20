-- Test-only volume fixture on the isolated database after records_catalog.
-- Substitute the generated test table prefix for PREFIX. Always roll back.
BEGIN;
SELECT request_id FROM PREFIX_outbox ORDER BY request_id;
WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i < 100)
INSERT INTO PREFIX_e_supplier(tenant,principal,c_id,c_revision,c_finalized,c_name)
SELECT 'acme','alice','vendor'||i,1,0,'name'||i FROM n;
WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i < 10000)
INSERT INTO PREFIX_e_item(tenant,principal,c_id,c_revision,c_finalized,c_price,c_sku,c_supplier,c_units,c_cost)
SELECT 'acme','alice','item'||i,1,0,105,'bulkpart'||i,'vendor'||(1+i%100),1,105 FROM n;
ANALYZE PREFIX_e_item;
SELECT COUNT(*) FROM PREFIX_e_item;
-- PLAN
SELECT c_sku,c_id FROM PREFIX_e_item WHERE tenant='acme' AND principal='alice' AND c_supplier='vendor1' AND SEARCH(c_sku,'part')>0 ORDER BY c_id ASC LIMIT 2 OFFSET 0;
ROLLBACK;
