SELECT case_id,offer_revision AS revision,finding,version,digest,attestation FROM review_clearance
WHERE case_id=?1 AND offer_revision=?2 AND finding=?3 AND finding<>'gifted_deposit' AND version=?4 AND digest=?5 AND attestation=?6
