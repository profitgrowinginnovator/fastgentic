"""Exercise the local workforce storage contract against independent SQLite connections."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import sqlite3
import tempfile
import threading

SQL = Path(__file__).resolve().parents[2] / "components/providers/sqlite/workforce"


def main():
    claim = (SQL / "claim.sql").read_text()
    with tempfile.TemporaryDirectory() as root:
        path = Path(root) / "workforce.db"
        db = sqlite3.connect(path, isolation_level=None)
        db.executescript((SQL / "schema.sql").read_text())
        for actor in ("alice", "bob"):
            db.execute("INSERT INTO worker VALUES ('tenant',?,'firm',1,1)", (actor,))
            db.execute(
                "INSERT INTO qualification VALUES ('tenant',?,'EW','review')", (actor,)
            )
            db.execute("INSERT INTO clearance VALUES ('tenant',?,'case')", (actor,))
        for task in ("first", "second"):
            db.execute(
                "INSERT INTO offer VALUES ('tenant',?,'case','firm','EW','review',100,0,NULL)",
                (task,),
            )
        barrier = threading.Barrier(2, timeout=5)

        def attempt(
            actor, task="first", tenant="tenant", now=99, revision=0, race=False
        ):
            conn = sqlite3.connect(path, isolation_level=None, timeout=5)
            try:
                if race:
                    barrier.wait()
                return conn.execute(
                    claim,
                    {
                        "actor": actor,
                        "task": task,
                        "tenant": tenant,
                        "now": now,
                        "revision": revision,
                    },
                ).fetchall()
            finally:
                conn.close()

        for change in ({"tenant": "other"}, {"now": 100}, {"revision": 1}):
            assert not attempt("alice", **change)
        with ThreadPoolExecutor(max_workers=2) as pool:
            results = list(pool.map(lambda a: attempt(a, race=True), ("alice", "bob")))
        assert sorted(results) == [[], [(1,)]], results
        (winner,) = db.execute(
            "SELECT assignee FROM offer WHERE task='first'"
        ).fetchone()
        loser = "alice" if winner == "bob" else "bob"
        assert not attempt(winner, "second")
        db.execute("SAVEPOINT expiry")
        db.execute("UPDATE offer SET deadline=98 WHERE task='first'")
        assert attempt_in_transaction(db,claim,winner)==[(1,)]
        db.execute("ROLLBACK TO expiry")
        db.execute("RELEASE expiry")
        for field, value in (("active", 0), ("firm", "other")):
            db.execute("SAVEPOINT policy")
            db.execute(f"UPDATE worker SET {field}=? WHERE actor=?", (value, loser))
            assert not attempt_in_transaction(db, claim, loser)
            db.execute("ROLLBACK TO policy")
            db.execute("RELEASE policy")
        for table in ("qualification", "clearance"):
            db.execute("SAVEPOINT policy")
            db.execute(f"DELETE FROM {table} WHERE actor=?", (loser,))
            assert not attempt_in_transaction(db, claim, loser)
            db.execute("ROLLBACK TO policy")
            db.execute("RELEASE policy")
        db.close()
        assert attempt(loser, "second") == [(1,)]
        print(
            f"SQLite {sqlite3.sqlite_version}: two concurrent claims, one winner; reopened second claim passed"
        )
        print(
            "Cross-tenant, expired, stale revision, capacity, revoked, wrong firm, missing qualification and missing conflict clearance denied"
        )


def attempt_in_transaction(db, claim, actor):
    return db.execute(
        claim, dict(actor=actor, task="second", tenant="tenant", now=99, revision=0)
    ).fetchall()


if __name__ == "__main__":
    main()
