CREATE TABLE IF NOT EXISTS research_grant(
 tenant TEXT NOT NULL, actor TEXT NOT NULL, case_id TEXT NOT NULL,
 revision INTEGER NOT NULL, PRIMARY KEY(tenant,actor,case_id),
 FOREIGN KEY(tenant,actor,case_id) REFERENCES matter_assignment(tenant,actor,case_id) ON DELETE CASCADE,
 FOREIGN KEY(case_id,revision) REFERENCES offer(case_id,revision)
) STRICT;
