SELECT o.case_id, o.revision,
 (SELECT count(*) FROM offer p WHERE p.case_id=o.case_id AND p.status='proposed') AS pending_offer,
 2-(SELECT count(*) FROM participant p WHERE p.case_id=o.case_id) AS missing_instructions,
 2-(SELECT count(*) FROM shared_fact f WHERE f.case_id=o.case_id AND f.revision=o.revision AND f.kind IN ('buyer_legal','seller_legal')) AS missing_legal,
 NOT EXISTS(SELECT 1 FROM settlement s WHERE s.case_id=o.case_id AND s.revision=o.revision) AS missing_ledger,
 NOT EXISTS(SELECT 1 FROM shared_fact f WHERE f.case_id=o.case_id AND f.revision=o.revision AND f.kind='confirmed_funds') AS missing_funds,
 NOT EXISTS(SELECT 1 FROM completion_calendar c WHERE c.case_id=o.case_id AND c.revision=o.revision AND c.reached=1) AS awaiting_date,
 (SELECT count(*) FROM payment_hold h WHERE h.case_id=o.case_id AND h.revision=o.revision AND h.verification IS NULL) AS unresolved_alerts,
 EXISTS(SELECT 1 FROM completion_event e WHERE e.case_id=o.case_id AND e.revision=o.revision AND e.event IN ('legal_escalation','withdrawn')) AS stopped
 FROM offer o WHERE o.case_id=?1 AND o.status='accepted'
