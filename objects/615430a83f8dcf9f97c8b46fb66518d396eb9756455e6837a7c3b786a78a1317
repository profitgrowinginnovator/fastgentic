INSERT INTO case_booking(case_id, booking_status, reference)
SELECT ?1,?2,?3 WHERE EXISTS (
    SELECT 1 FROM disruption WHERE case_id=?1 AND status='approved'
) AND ((?2='booked' AND ?3='DEMO-'||?1) OR (?2='booking_failed' AND ?3='')) ON CONFLICT(case_id) DO UPDATE SET booking_status=excluded.booking_status, reference=excluded.reference WHERE case_booking.booking_status='booking_failed' AND excluded.booking_status='booked'
