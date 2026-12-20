-- Extend the existing worker, qualification and clearance directory.
CREATE TABLE IF NOT EXISTS worker_role(
 tenant TEXT NOT NULL, actor TEXT NOT NULL, role TEXT NOT NULL,
 PRIMARY KEY(tenant,actor,role), FOREIGN KEY(tenant,actor) REFERENCES worker
);
CREATE TABLE IF NOT EXISTS work_item(
 tenant TEXT NOT NULL, task TEXT NOT NULL, queue TEXT NOT NULL,
 requester TEXT NOT NULL, revision INTEGER NOT NULL, assignee TEXT,
 due INTEGER NOT NULL, expiry INTEGER NOT NULL, terminal INTEGER NOT NULL,
 state TEXT NOT NULL, PRIMARY KEY(tenant,task)
);
CREATE INDEX IF NOT EXISTS work_queue ON work_item(tenant,queue,terminal,due,task);
CREATE INDEX IF NOT EXISTS work_capacity ON work_item(tenant,assignee,terminal,expiry);
CREATE TABLE IF NOT EXISTS work_audit(
 tenant TEXT NOT NULL,task TEXT NOT NULL,revision INTEGER NOT NULL,
 actor TEXT NOT NULL, action TEXT NOT NULL, at_ms INTEGER NOT NULL,
 binding TEXT NOT NULL, payload TEXT NOT NULL,
 PRIMARY KEY(tenant,task,revision), FOREIGN KEY(tenant,task) REFERENCES work_item
);
CREATE TABLE IF NOT EXISTS work_event(
 tenant TEXT NOT NULL,task TEXT NOT NULL,subscription TEXT NOT NULL,receipt TEXT NOT NULL,
 PRIMARY KEY(tenant,task), FOREIGN KEY(tenant,task) REFERENCES work_item
);
-- The authorized document service updates this projection, never reviewers.
-- Old revisions remain addressable for the audit trail.
CREATE TABLE IF NOT EXISTS work_evidence(
 tenant TEXT NOT NULL,subject TEXT NOT NULL,document TEXT NOT NULL,
 title TEXT NOT NULL CHECK(length(title) BETWEEN 1 AND 120),
 preview TEXT NOT NULL CHECK(length(preview) BETWEEN 1 AND 2000),
 current INTEGER NOT NULL CHECK(current IN (0,1)),
 PRIMARY KEY(tenant,subject,document)
);
CREATE UNIQUE INDEX IF NOT EXISTS current_work_evidence ON work_evidence(tenant,subject) WHERE current=1;
