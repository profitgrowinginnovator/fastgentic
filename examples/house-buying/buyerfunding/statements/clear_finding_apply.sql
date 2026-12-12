INSERT INTO review_clearance(case_id,offer_revision,finding,version,digest,attestation)
SELECT o.case_id,o.revision,r.finding,r.version,r.digest,?6 FROM offer o JOIN review_requirement r USING(case_id)
WHERE o.case_id=?1 AND o.revision=?2 AND r.finding=?3 AND r.finding<>'gifted_deposit' AND r.version=?4 AND r.digest=?5 AND length(?6)=64 AND ?6 NOT GLOB '*[^0-9a-f]*'
ON CONFLICT DO NOTHING
