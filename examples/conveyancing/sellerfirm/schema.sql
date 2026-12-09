BEGIN;
CREATE TABLE question (
 case_id TEXT NOT NULL, subject TEXT NOT NULL, revision INTEGER NOT NULL,
 status TEXT NOT NULL CHECK(status IN ('open','answered','authorised','closed')),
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
INSERT INTO question(case_id,subject,revision,status) VALUES ('FG-CONV-001','extension-certificate',1,'open');
PRAGMA user_version=1;
COMMIT;
