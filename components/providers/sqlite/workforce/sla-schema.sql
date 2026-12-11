-- Opt-in schema for newly created bounded demo SLA profiles; never auto-migrate an existing store.
CREATE TABLE claim_lease (
 tenant TEXT NOT NULL, task TEXT NOT NULL, actor TEXT NOT NULL,
 claim_revision INTEGER NOT NULL, deadline INTEGER NOT NULL, lease_ms INTEGER NOT NULL,
 PRIMARY KEY(tenant,task)
);
CREATE TABLE claim_lease_history (
 tenant TEXT NOT NULL, task TEXT NOT NULL, revision INTEGER NOT NULL,
 actor TEXT NOT NULL, deadline INTEGER NOT NULL, action TEXT NOT NULL,
 PRIMARY KEY(tenant,task,revision)
);
