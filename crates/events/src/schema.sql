PRAGMA foreign_keys=ON;
PRAGMA synchronous=FULL;
CREATE TABLE IF NOT EXISTS authority(singleton INTEGER PRIMARY KEY CHECK(singleton=1), tenant TEXT NOT NULL, signer BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS subscriptions(pin TEXT PRIMARY KEY,name TEXT NOT NULL,revision INTEGER NOT NULL, body BLOB NOT NULL,signature BLOB NOT NULL, UNIQUE(name,revision));
CREATE TABLE IF NOT EXISTS deliveries(
 seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT UNIQUE NOT NULL,
 name TEXT NOT NULL, pin TEXT NOT NULL REFERENCES subscriptions(pin),
 event TEXT NOT NULL, scheduled INTEGER, ordering TEXT, created INTEGER NOT NULL,
 state TEXT NOT NULL CHECK(state IN ('outbox','sent','ready','leased','waiting','done','dead')),
 due INTEGER NOT NULL, fence INTEGER NOT NULL DEFAULT 0,
 failures INTEGER NOT NULL DEFAULT 0, execution TEXT, reason TEXT
);
CREATE INDEX IF NOT EXISTS stream_order ON deliveries(name,ordering,seq) WHERE state NOT IN ('done','dead');
CREATE INDEX IF NOT EXISTS pending ON deliveries(name,state,due,seq);
CREATE TABLE IF NOT EXISTS inbox(id TEXT PRIMARY KEY REFERENCES deliveries(id),received INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS emissions(seq INTEGER PRIMARY KEY AUTOINCREMENT,id TEXT NOT NULL UNIQUE REFERENCES deliveries(id),event TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS audit(seq INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, id TEXT NOT NULL, operation TEXT NOT NULL, actor TEXT NOT NULL, at INTEGER NOT NULL);
CREATE TRIGGER IF NOT EXISTS audit_keep BEFORE DELETE ON audit BEGIN SELECT RAISE(ABORT,'immutable'); END;
CREATE TRIGGER IF NOT EXISTS audit_fixed BEFORE UPDATE ON audit BEGIN SELECT RAISE(ABORT,'immutable'); END;
CREATE INDEX IF NOT EXISTS dead_cursor ON audit(id,seq) WHERE operation='dead';
CREATE TABLE IF NOT EXISTS schedules(
 name TEXT PRIMARY KEY, pin TEXT NOT NULL REFERENCES subscriptions(pin),
 state TEXT NOT NULL CHECK(state IN ('active','paused','cancelled','finished')),
 generation INTEGER NOT NULL DEFAULT 1, next_ms INTEGER, last_id TEXT REFERENCES deliveries(id)
);
CREATE TABLE IF NOT EXISTS occurrences(
 delivery TEXT PRIMARY KEY REFERENCES deliveries(id), name TEXT NOT NULL,
 revision INTEGER NOT NULL, instant INTEGER NOT NULL, UNIQUE(name,revision,instant)
);
CREATE TABLE IF NOT EXISTS schedule_authority(
 delivery TEXT PRIMARY KEY REFERENCES occurrences(delivery), identity TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS delivery_window ON deliveries(name,created,id);
CREATE TABLE IF NOT EXISTS forward_offsets(
 destination TEXT NOT NULL, origin TEXT NOT NULL,
 last_seq INTEGER NOT NULL CHECK(last_seq>0),
 PRIMARY KEY(destination,origin)
);
