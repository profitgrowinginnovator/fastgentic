SELECT matter.case_id, matter.address, matter.stage,
       printf('£%,d.%02d', accepted.price_pence / 100, accepted.price_pence % 100) AS accepted_price,
       CASE matter.stage WHEN 'Withdrawn' THEN 'Stopped'
         WHEN 'Before exchange' THEN 'Current' ELSE 'Reached' END AS legal_checks,
       CASE matter.stage WHEN 'Withdrawn' THEN 'Stopped'
         WHEN 'Before exchange' THEN 'Upcoming'
         WHEN 'Exchanged' THEN 'Current' ELSE 'Reached' END AS exchange,
       CASE matter.stage WHEN 'Withdrawn' THEN 'Stopped'
         WHEN 'Completed' THEN 'Reached' WHEN 'Registered' THEN 'Reached'
         ELSE 'Upcoming' END AS completion,
       json_object(
         'milestones', json_array(
           json_object('id','offer','label','Offer agreed'),
           json_object('id','legal','label','Legal checks'),
           json_object('id','exchange','label','Exchange'),
           json_object('id','completion','label','Completion'),
           json_object('id','registration','label','Registration')
         ),
         'exceptions', json_array(json_object('id','withdrawn','label','The sale has been withdrawn.')),
         'current', CASE matter.stage
           WHEN 'Withdrawn' THEN 'withdrawn'
           WHEN 'Before exchange' THEN 'legal'
           WHEN 'Exchanged' THEN 'exchange'
           WHEN 'Completed' THEN 'completion'
           WHEN 'Registered' THEN 'registration'
         END
       ) AS timeline,
       CASE
         WHEN matter.stage='Registered' THEN 'Simulated registration has been recorded.'
         WHEN matter.stage='Withdrawn' THEN 'The sale has been withdrawn.'
         WHEN EXISTS (SELECT 1 FROM payment_hold h WHERE h.case_id=matter.case_id AND h.revision=accepted.revision AND h.verification IS NULL) THEN 'Payment checks are on hold. Contact your conveyancer before proceeding.'
         WHEN EXISTS (SELECT 1 FROM completion_event e WHERE e.case_id=matter.case_id AND e.revision=accepted.revision AND e.event='legal_escalation') THEN 'Legal review is required before completion.'
         WHEN EXISTS (SELECT 1 FROM offer o WHERE o.case_id=matter.case_id AND o.status='proposed') THEN 'A revised offer is awaiting a decision. Exchange is paused.'
         WHEN notice.body IS NOT NULL THEN notice.body
         WHEN matter.stage='Completed' THEN 'The sale has completed. Registration is outstanding.'
         WHEN entry.perspective IS NULL THEN 'Review the current stage and shared case records.'
         WHEN matter.stage = 'Exchanged' THEN 'Contracts have exchanged. Look for completion updates from your conveyancer.'
         WHEN NOT EXISTS (
           SELECT 1 FROM participant p
           WHERE p.case_id = matter.case_id AND p.role = entry.perspective
         ) THEN 'Your conveyancer’s instruction has yet to be recorded.'
         ELSE 'Legal checks are in progress. Review shared documents and look for updates from your conveyancer.'
       END AS next_step,
       coalesce((
         SELECT request.request_id
         FROM matter_document_request request
         WHERE request.tenant=assignment.tenant AND request.actor=assignment.actor
           AND request.case_id=assignment.case_id AND request.is_open=1
           AND NOT EXISTS (
             SELECT 1 FROM matter_document_submission submission
             WHERE submission.tenant=request.tenant AND submission.actor=request.actor
               AND submission.case_id=request.case_id AND submission.request_id=request.request_id
           )
         ORDER BY request.request_id LIMIT 1
       ), '') AS submission_request,
       coalesce((
         SELECT json_object(
           'case_id',job.case_id,'submitter',job.submitter,'request_id',job.request_id,
           'pmd_sha256',job.pmd_sha256,'document_id',job.document_id,'revision',job.revision,'title',job.title
         )
         FROM matter_publication_job job
         JOIN matter_publication_authority authority USING (tenant,actor,case_id)
         WHERE job.tenant=assignment.tenant AND job.actor=assignment.actor
           AND job.case_id=assignment.case_id
           AND job.revision=(
             SELECT coalesce(max(document.revision),0)+1 FROM matter_document document
             WHERE document.case_id=job.case_id AND document.document_id=job.document_id
           )
           AND NOT EXISTS (
             SELECT 1 FROM matter_publication_receipt receipt
             WHERE receipt.tenant=job.tenant AND receipt.case_id=job.case_id
               AND receipt.submitter=job.submitter AND receipt.request_id=job.request_id
               AND receipt.pmd_sha256=job.pmd_sha256
           )
         ORDER BY job.document_id, job.revision LIMIT 1
       ), '') AS publication_task,
       coalesce(tasks.exchange_task,'') AS exchange_task,
       coalesce(tasks.complete_task,'') AS complete_task,
       coalesce(tasks.release_keys_task,'') AS release_keys_task,
       coalesce(tasks.register_task,'') AS register_task,
       CASE WHEN review.case_id IS NULL THEN '' ELSE json_object('case_id',review.case_id,'revision',review.revision,'price_pence',review.price_pence) END AS price_task,
       CASE WHEN proposal.case_id IS NULL THEN 'No pending changes'
            WHEN review.case_id IS NULL THEN 'Waiting for a decision'
            ELSE printf('Revised offer · £%,d.%02d · Revision %d',review.price_pence/100,review.price_pence%100,review.revision) END AS price_summary
FROM matter_assignment AS assignment
JOIN portfolio_matter AS matter ON matter.case_id = assignment.case_id
JOIN offer AS accepted ON accepted.case_id = matter.case_id AND accepted.status = 'accepted'
LEFT JOIN matter_notice notice ON notice.tenant=assignment.tenant AND notice.case_id=matter.case_id AND notice.revision=accepted.revision
LEFT JOIN offer proposal ON proposal.case_id=matter.case_id AND proposal.status='proposed'
LEFT JOIN matter_price_review review ON review.tenant=assignment.tenant AND review.actor=assignment.actor AND review.case_id=matter.case_id
LEFT JOIN matter_workspace_entry entry
  ON entry.tenant = assignment.tenant AND entry.actor = assignment.actor
  AND entry.case_id = assignment.case_id
LEFT JOIN (
  SELECT tenant,actor,case_id,
         max(CASE WHEN event='exchanged' THEN json_object('case_id',case_id,'revision',revision,'evidence',evidence) END) AS exchange_task,
         max(CASE WHEN event='completed' THEN json_object('case_id',case_id,'revision',revision,'evidence',evidence) END) AS complete_task,
         max(CASE WHEN event='keys_released' THEN json_object('case_id',case_id,'revision',revision,'evidence',evidence) END) AS release_keys_task,
         max(CASE WHEN event='registered' THEN json_object('case_id',case_id,'revision',revision,'evidence',evidence) END) AS register_task
  FROM matter_ready
  WHERE tenant=?1 AND actor=?2 AND case_id=?3
  GROUP BY tenant,actor,case_id
) tasks ON tasks.tenant=assignment.tenant AND tasks.actor=assignment.actor AND tasks.case_id=assignment.case_id
WHERE assignment.tenant = ?1 AND assignment.actor = ?2 AND assignment.case_id = ?3
