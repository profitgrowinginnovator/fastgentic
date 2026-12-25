SELECT d.title, d.pmd_sha256,
       (SELECT count(*) FROM matter_document_asset asset WHERE asset.case_id=d.case_id
        AND asset.document_id=d.document_id AND asset.revision=d.revision AND asset.format='page') AS page_count,
       EXISTS (SELECT 1 FROM matter_document_review_current review
         WHERE review.tenant=a.tenant AND review.actor=a.actor
         AND review.case_id=d.case_id AND review.document_id=d.document_id
         AND review.revision=d.revision AND review.reviewed=0) AS review_due,
       EXISTS (SELECT 1 FROM matter_document_approval approval
         JOIN matter_publication_receipt publication
           USING (tenant,case_id,document_id,revision)
         WHERE approval.tenant=a.tenant AND approval.actor=a.actor
           AND approval.case_id=d.case_id AND approval.document_id=d.document_id
           AND approval.revision=d.revision AND approval.approved_sha256 IS NULL
           AND approval.actor NOT IN (publication.actor,publication.submitter)
           AND d.pmd_sha256=publication.pmd_sha256
           AND NOT EXISTS (
             SELECT 1 FROM matter_document newer
             WHERE newer.case_id=d.case_id AND newer.document_id=d.document_id
               AND newer.revision>d.revision
           )) AS approval_due
FROM matter_assignment a
JOIN matter_document_grant g
  ON g.tenant = a.tenant AND g.actor = a.actor AND g.case_id = a.case_id
JOIN matter_document d
  ON d.case_id = g.case_id AND d.document_id = g.document_id AND d.revision = g.revision
WHERE a.tenant = ?1 AND a.actor = ?2 AND a.case_id = ?3
  AND g.document_id = ?4 AND g.revision = ?5
