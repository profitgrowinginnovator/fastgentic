BEGIN;
CREATE TABLE offer (
    offer_id INTEGER PRIMARY KEY,
    case_id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    price_pence INTEGER NOT NULL CHECK (price_pence BETWEEN 1 AND 100000000000),
    status TEXT NOT NULL CHECK (status IN ('accepted', 'proposed')),
    UNIQUE (case_id, revision)
) STRICT;
CREATE UNIQUE INDEX one_accepted_offer ON offer(case_id) WHERE status = 'accepted';
CREATE TABLE funding_evidence (
    case_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    source TEXT NOT NULL CHECK (source IN ('mortgage', 'savings', 'gift')),
    amount_pence INTEGER NOT NULL CHECK (amount_pence BETWEEN 0 AND 100000000000),
    PRIMARY KEY (case_id, revision, source),
    FOREIGN KEY (case_id, revision) REFERENCES offer(case_id, revision)
) STRICT;
-- One fictional buyer-firm case. The gift is part of the buyer contribution.
INSERT INTO offer(case_id, revision, price_pence, status) VALUES ('FG-CONV-001', 1, 62500000, 'accepted');
INSERT INTO funding_evidence VALUES
    ('FG-CONV-001', 1, 'mortgage', 50000000),
    ('FG-CONV-001', 1, 'savings', 10000000),
    ('FG-CONV-001', 1, 'gift', 2500000);
PRAGMA user_version = 1;
COMMIT;
