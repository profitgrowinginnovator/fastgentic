INSERT INTO completion_event(case_id,revision,event,evidence) SELECT d.case_id,d.revision,'keys_released',?3 FROM active_deal d WHERE d.case_id=?1 AND d.revision=?2 AND length(?3)=64 AND ?3 NOT GLOB '*[^0-9a-f]*' AND EXISTS(SELECT 1 FROM completion_event x WHERE x.case_id=d.case_id AND x.revision=d.revision AND x.event='completed')
ON CONFLICT DO NOTHING
