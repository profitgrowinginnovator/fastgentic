INSERT INTO shared_fact(case_id,revision,kind,evidence) SELECT d.case_id,d.revision,'confirmed_funds',?3 FROM active_deal d WHERE d.case_id=?1 AND d.revision=?2 AND length(?3)=64 AND ?3 NOT GLOB '*[^0-9a-f]*' AND NOT EXISTS(SELECT 1 FROM completion_event x WHERE x.case_id=d.case_id AND x.revision=d.revision AND x.event='completed')
ON CONFLICT DO NOTHING
