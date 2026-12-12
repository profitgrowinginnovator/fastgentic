SELECT r.case_id,o.revision,r.finding,r.document,r.version,r.digest,
       CASE WHEN c.attestation IS NULL THEN 'requires_review' ELSE 'cleared' END AS disposition
FROM review_requirement r
JOIN offer o ON o.case_id=r.case_id AND o.revision=?2
LEFT JOIN review_clearance c ON c.case_id=r.case_id AND c.offer_revision=o.revision
  AND c.finding=r.finding AND c.version=r.version AND c.digest=r.digest
WHERE r.case_id=?1 AND r.finding=?3
