WITH snapshot AS (
 SELECT o.case_id,o.revision,o.price_pence,
 (SELECT count(*) FROM funding_evidence f WHERE f.case_id=o.case_id AND f.revision=o.revision AND f.evidence IS NOT NULL) AS verified_sources,
 (SELECT sum(amount_pence) FROM funding_evidence f WHERE f.case_id=o.case_id AND f.revision=o.revision) AS funds,
 (SELECT count(*) FROM review_requirement r WHERE r.case_id=o.case_id) AS required_reviews,
 (SELECT count(*) FROM review_clearance c JOIN review_requirement r ON c.case_id=r.case_id AND c.finding=r.finding AND c.version=r.version AND c.digest=r.digest
   WHERE c.case_id=o.case_id AND c.offer_revision=o.revision) AS cleared_reviews
 FROM offer o WHERE o.case_id=?1 AND o.revision=?2)
SELECT case_id,revision,price_pence,verified_sources,required_reviews,cleared_reviews,
 CASE WHEN verified_sources=3 AND funds=price_pence AND required_reviews>0 AND required_reviews=cleared_reviews THEN 'ready' ELSE 'blocked' END AS status FROM snapshot
