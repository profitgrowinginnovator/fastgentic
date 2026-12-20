CREATE TABLE IF NOT EXISTS research_grant(
 tenant TEXT NOT NULL, actor TEXT NOT NULL, case_id TEXT NOT NULL,
 revision INTEGER NOT NULL, PRIMARY KEY(tenant,actor,case_id),
 FOREIGN KEY(tenant,actor,case_id) REFERENCES matter_assignment(tenant,actor,case_id) ON DELETE CASCADE,
 FOREIGN KEY(case_id,revision) REFERENCES offer(case_id,revision)
) STRICT;

-- Exact source grants are scoped to the same person, matter and accepted revision.
CREATE TABLE IF NOT EXISTS research_source(
 tenant TEXT NOT NULL, actor TEXT NOT NULL, case_id TEXT NOT NULL,
 revision INTEGER NOT NULL, name TEXT NOT NULL CHECK(length(name) BETWEEN 1 AND 80),
 version INTEGER NOT NULL CHECK(version>0),
 sha256 TEXT NOT NULL CHECK(length(sha256)=64 AND sha256 NOT GLOB '*[^0-9a-f]*'),
 PRIMARY KEY(tenant,actor,case_id,revision,name),
 FOREIGN KEY(tenant,actor,case_id) REFERENCES research_grant(tenant,actor,case_id) ON DELETE CASCADE
) STRICT;
