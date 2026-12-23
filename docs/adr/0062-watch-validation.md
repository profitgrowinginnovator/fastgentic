# 0062 · Reuse prepared code during watch validation

Proposed for PC-14. Extends [ADR 0051](0051-engine-local-preparation.md).
The guest ABI and signed portable format stay unchanged.

## Decision

Watch used to build a new engine to validate each candidate, recompile the
baseline and retained objects, then compile the new object again when
the serving host observed the approval. The signed benchmark isolates
registration as the largest cold cost. Preserve the disposable validator
and share the engine with its in-memory preparation index.

Only the trusted embedding supplies a source. The deployment is read again.
The engine must use the same memory reservation, currently its only variable
setting. A mismatch or missing source takes the ordinary fresh engine path.
Any future configurable engine or linker option must participate in this
comparison. Engine and plans have one lifetime and cannot be paired across
different configurations. The plan key remains the verified component digest.
No serialized native code is accepted.

Routes, retained versions, signer state, policy, admission limits, grants,
stores, files, provider bindings and diagnostics sinks remain separate.
The validator only stages registry applications. Reusing a plan still
requires verifying the portable bytes and authorization in each domain.
The resident host observes a new version only through the approved index.
Stale or rejected edits may occupy cache space but cannot publish a route.
Keep the deployment lock, expected revision, source recheck, durable
approval, live refresh, historical pins and rollback checks unchanged.

## Limits and rollback

The two users share one compile permit and one LRU of eight entries and
64 MiB of source. Hits, compilation counts and retained source metrics
aggregate both users. Active versions own their plans separately. Those
bounds do not cap machine code or RSS. A validation miss can delay other
misses or evict a reusable entry. Admission remains correct after eviction.
Dropping the last owner releases the cache. Remove the watch source
argument to return to fresh validation without migrating any data.
