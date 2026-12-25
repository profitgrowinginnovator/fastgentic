SELECT ?1 AS tenant, ?2 AS actor,
       coalesce((
         SELECT submission.byte_count
         FROM matter_publication_authority authority
         JOIN matter_assignment assignment USING (tenant,actor,case_id)
         JOIN matter_document_submission submission
           ON submission.tenant=authority.tenant AND submission.case_id=authority.case_id
         WHERE authority.tenant=?1 AND authority.actor=?2 AND authority.case_id=?3
           AND submission.actor=?4 AND submission.request_id=?5 AND submission.pmd_sha256=?6
       ),0) AS byte_count
