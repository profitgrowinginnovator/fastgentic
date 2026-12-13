INSERT INTO completion_event(case_id,revision,event,evidence)
SELECT case_id,revision,'exchanged',?3 FROM exchange_ready
WHERE case_id=?1 AND revision=?2 AND length(?3)=64 AND ?3 NOT GLOB '*[^0-9a-f]*'
ON CONFLICT DO NOTHING
