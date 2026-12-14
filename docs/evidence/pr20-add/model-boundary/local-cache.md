# Local runtime cache policy

Each native development store owns a cache for one exact scope. Both config and
secret caches retain at most 32 entries for one second. Config entries larger
than 64 KiB are not cached. Secret entries are at most 4 KiB; retained secret
copies use pinned zeroize 1.9.2 on eviction/drop. Other temporary Rust/SDK copies,
allocator behaviour and caller-owned strings are not guaranteed erased.

Every access checks the current grant before consulting storage or cache. Under
the existing bounded owner-only lock, it opens the actual file without following
links and rechecks owner, mode, link count and bounded length. Device/inode,
length, ctime and mtime including nanoseconds identify the current atomic file.
Changed file identities clear the cache before resolution; writes clear the
local cache before attempting mutation, including uncertain commit failures.
Deletion, unreadable files, changed permissions and lock failures fail closed.
There is no stale-on-outage fallback and no cached authorization decision.

This local filesystem protocol needs no event delivery: another process's atomic
update changes the checked file identity. Runtime record versions remain part of
validated records. TTL bounds retention even when a filesystem cannot reliably
signal a change; permission/identity checks still occur on every call. These are
local-filesystem guarantees, not distributed/network-partition guarantees.
Signed config invocations keep no cross-invocation in-memory cache; they read
bounded consistent file snapshots with an explicit configuration-only mount.

Actual tests on 2026-12-12, exit 0:

- Six real file tests passed, including independent reader/writer stores with
  warm config/secret caches, update/delete/restore, revoked grants and permission
  changes. Cache capacity, expiry and missing-file eviction regression passed.
- Real signed worker -> P3 -> native Rig -> HTTP -> SQLite integration passed
  in 72.87 seconds, including live credential removal/restoration and no replay
  of an uncertain model effect.
- CLI/store all-target Clippy with warnings denied passed.

Cloud invalidation, identity refresh/expiry integration, encrypted storage and
Windows ACL qualification remain open acceptance requirements.
