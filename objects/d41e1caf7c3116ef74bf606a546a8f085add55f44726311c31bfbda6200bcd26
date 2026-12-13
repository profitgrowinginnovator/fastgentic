WITH funds AS (
    SELECT case_id, revision, SUM(amount_pence) AS confirmed_pence
    FROM funding_evidence WHERE case_id = ?1 AND revision = ?2 GROUP BY case_id, revision
)
SELECT o.case_id, o.revision, o.price_pence, o.status,
       COALESCE(f.confirmed_pence, 0) AS confirmed_pence,
       o.price_pence - COALESCE(f.confirmed_pence, 0) AS balance_pence,
       CASE WHEN f.case_id IS NULL THEN 'requires_confirmation'
            WHEN f.confirmed_pence = o.price_pence THEN 'balanced'
            ELSE 'requires_reconciliation' END AS funding_status
FROM offer AS o LEFT JOIN funds AS f USING (case_id, revision)
WHERE o.case_id = ?1 AND o.revision = ?2
