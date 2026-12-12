INSERT INTO completion_event(case_id,revision,event,evidence) SELECT d.case_id,d.revision,'withdrawn',?3 FROM offer d WHERE d.status='accepted' AND d.case_id=?1 AND d.revision=?2 AND length(?3)=64 AND ?3 NOT GLOB '*[^0-9a-f]*' AND NOT EXISTS(SELECT 1 FROM completion_event x WHERE x.case_id=d.case_id AND x.revision=d.revision AND x.event='exchanged')
ON CONFLICT DO NOTHING
