SELECT coalesce(sum(quantity),0) AS quantity FROM item
WHERE tenant=?1 AND actor=?2 AND sku=?3
