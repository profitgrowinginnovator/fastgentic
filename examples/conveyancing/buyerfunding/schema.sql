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
    evidence TEXT CHECK(evidence IS NULL OR length(evidence)=64),
    PRIMARY KEY (case_id, revision, source),
    FOREIGN KEY (case_id, revision) REFERENCES offer(case_id, revision)
) STRICT;
-- One fictional buyer-firm case. The gift is part of the buyer contribution.
INSERT INTO offer(case_id, revision, price_pence, status) VALUES ('FG-CONV-001', 1, 62500000, 'accepted');
INSERT INTO funding_evidence(case_id,revision,source,amount_pence) VALUES
    ('FG-CONV-001', 1, 'mortgage', 50000000),
    ('FG-CONV-001', 1, 'savings', 10000000),
    ('FG-CONV-001', 1, 'gift', 2500000);
-- Signed fixture policy: these document classes require independent review.
CREATE TABLE review_requirement (
  case_id TEXT NOT NULL,
  finding TEXT NOT NULL,
  document TEXT NOT NULL,
  version INTEGER NOT NULL CHECK(version > 0),
  digest TEXT NOT NULL CHECK(length(digest) = 64),
  PRIMARY KEY(case_id,finding)
) STRICT;
CREATE TABLE review_clearance (
  case_id TEXT NOT NULL,
  offer_revision INTEGER NOT NULL,
  finding TEXT NOT NULL,
  version INTEGER NOT NULL,
  digest TEXT NOT NULL,
  attestation TEXT NOT NULL CHECK(length(attestation) > 0),
  PRIMARY KEY(case_id,offer_revision,finding),
  FOREIGN KEY(case_id,offer_revision) REFERENCES offer(case_id,revision),
  FOREIGN KEY(case_id,finding) REFERENCES review_requirement(case_id,finding)
) STRICT;
INSERT INTO review_requirement VALUES ('FG-CONV-001','covenant_consent','title-register',1,'94b4a9df477fd08149d1c327c9c3507163e0a64d0d0aff2378ec2f21fbe37de4');
INSERT INTO review_requirement VALUES ('FG-CONV-001','missing_certificate','property-form',1,'d29bb16d4a12f222962ce6a174554165d03062c69c07546488fd9c374efc2955');
INSERT INTO review_requirement VALUES ('FG-CONV-001','gifted_deposit','gift',1,'079e228dc95d9a62826eae7702e80f3562db3257bc766a001f34dc95ada15555');
PRAGMA user_version = 1;
COMMIT;
