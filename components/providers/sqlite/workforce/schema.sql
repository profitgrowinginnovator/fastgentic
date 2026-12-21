-- Directory and conflict clearance are maintained by the operator, separately from task actions.
PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS worker (
    tenant TEXT NOT NULL, actor TEXT NOT NULL, firm TEXT NOT NULL,
    capacity INTEGER NOT NULL CHECK (capacity >= 0),
    active INTEGER NOT NULL CHECK (active IN (0, 1)),
    PRIMARY KEY (tenant, actor)
);
CREATE TABLE IF NOT EXISTS qualification (
    tenant TEXT NOT NULL, actor TEXT NOT NULL, jurisdiction TEXT NOT NULL, skill TEXT NOT NULL,
    PRIMARY KEY (tenant, actor, jurisdiction, skill),
    FOREIGN KEY (tenant, actor) REFERENCES worker
);
CREATE TABLE IF NOT EXISTS clearance (
    tenant TEXT NOT NULL, actor TEXT NOT NULL, case_id TEXT NOT NULL,
    PRIMARY KEY (tenant, actor, case_id),
    FOREIGN KEY (tenant, actor) REFERENCES worker
);
CREATE TABLE IF NOT EXISTS offer (
    tenant TEXT NOT NULL, task TEXT NOT NULL, case_id TEXT NOT NULL, firm TEXT NOT NULL,
    jurisdiction TEXT NOT NULL, skill TEXT NOT NULL, deadline INTEGER NOT NULL,
    revision INTEGER NOT NULL DEFAULT 0 CHECK (revision >= 0), assignee TEXT,
    PRIMARY KEY (tenant, task),
    FOREIGN KEY (tenant, assignee) REFERENCES worker
);
CREATE INDEX IF NOT EXISTS offer_by_assignee ON offer (tenant, assignee);
CREATE TABLE IF NOT EXISTS review (
    tenant TEXT NOT NULL, task TEXT NOT NULL, original TEXT NOT NULL,
    phase TEXT NOT NULL DEFAULT 'claimed', draft TEXT, reviewed TEXT,
    reviewer TEXT, peer TEXT,
    PRIMARY KEY (tenant,task), FOREIGN KEY (tenant,task) REFERENCES offer
);
-- Trusted collaboration service records editor-verified versions for a particular task.
CREATE TABLE IF NOT EXISTS document_version (
    tenant TEXT NOT NULL, task TEXT NOT NULL, original TEXT NOT NULL, reviewed TEXT NOT NULL,
    PRIMARY KEY (tenant,task,original,reviewed),
    FOREIGN KEY (tenant,task) REFERENCES offer
);
CREATE TABLE IF NOT EXISTS review_history (
    tenant TEXT NOT NULL, task TEXT NOT NULL, revision INTEGER NOT NULL,
    actor TEXT NOT NULL, action TEXT NOT NULL, artifact TEXT,
    PRIMARY KEY (tenant,task,revision), FOREIGN KEY (tenant,task) REFERENCES offer
);
CREATE TABLE IF NOT EXISTS case_analysis (
    tenant TEXT NOT NULL, task TEXT NOT NULL, analysis TEXT NOT NULL,
    PRIMARY KEY(tenant,task), FOREIGN KEY(tenant,task) REFERENCES offer
);
CREATE TABLE IF NOT EXISTS research (
    tenant TEXT NOT NULL, task TEXT NOT NULL, case_id TEXT NOT NULL, execution TEXT NOT NULL,
    actor TEXT NOT NULL, child TEXT NOT NULL, original TEXT NOT NULL, result TEXT NOT NULL,
    PRIMARY KEY(tenant,execution), FOREIGN KEY(tenant,task) REFERENCES offer
);

CREATE TABLE IF NOT EXISTS review_enquiry (
    tenant TEXT NOT NULL, task TEXT NOT NULL, position INTEGER NOT NULL, question TEXT NOT NULL,
    PRIMARY KEY (tenant,task,position), FOREIGN KEY (tenant,task) REFERENCES review
);

CREATE TABLE IF NOT EXISTS review_receipt (
    tenant TEXT NOT NULL, actor TEXT NOT NULL, request_id TEXT NOT NULL,
    digest TEXT NOT NULL, reply TEXT NOT NULL, PRIMARY KEY(tenant, actor, request_id)
);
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
