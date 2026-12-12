BEGIN;
CREATE TABLE question (
 case_id TEXT NOT NULL, subject TEXT NOT NULL, revision INTEGER NOT NULL,
 status TEXT NOT NULL CHECK(status IN ('open','answered','authorised','closed')),
 question_text TEXT NOT NULL, review_task TEXT NOT NULL, deadline INTEGER NOT NULL,
 evidence TEXT NOT NULL DEFAULT '', reason TEXT NOT NULL DEFAULT '',
 PRIMARY KEY(case_id,subject)
) STRICT;
CREATE TABLE artifact (
 case_id TEXT NOT NULL, digest TEXT NOT NULL CHECK(length(digest)=64),
 document TEXT NOT NULL, version INTEGER NOT NULL CHECK(version>0),
 PRIMARY KEY(case_id,digest), UNIQUE(case_id,document,version)
) STRICT;
CREATE TABLE enquiry_history (
 case_id TEXT NOT NULL,subject TEXT NOT NULL,revision INTEGER NOT NULL,status TEXT NOT NULL,
 evidence TEXT NOT NULL,reason TEXT NOT NULL,PRIMARY KEY(case_id,subject,revision)
) STRICT;
CREATE TRIGGER track_enquiry AFTER UPDATE ON question BEGIN
 INSERT INTO enquiry_history VALUES (NEW.case_id,NEW.subject,NEW.revision,NEW.status,NEW.evidence,NEW.reason);
END;
CREATE TABLE case_source (
 case_id TEXT NOT NULL, document TEXT NOT NULL, version INTEGER NOT NULL,
 digest TEXT NOT NULL CHECK(length(digest)=64), PRIMARY KEY(case_id,document,version)
) STRICT;
INSERT INTO case_source VALUES ('FG-CONV-001','search',1,'345b441a95543d6c53899cc7a187f2bce2de7e6d9624f2fa122aa6039d1da977');
INSERT INTO case_source VALUES ('FG-CONV-001','draft-contract',1,'1f17f16f460fcb9d4713e5591352d37ffe3a1b71f961ab7db901d14e4f92c0e8');
CREATE TABLE assignment(case_id TEXT PRIMARY KEY,sender TEXT NOT NULL) STRICT;
INSERT INTO assignment VALUES('FG-CONV-001','buyer-firm');
PRAGMA user_version=1;
COMMIT;
