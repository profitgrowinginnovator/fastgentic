# PC-10 — Generic knowledge, retrieval and citation contracts

**Depends on:** PC-07, PC-08

**Planning status:** Accepted locally on 20 December 2026 at [7993d02](../../docs/evidence/PR-PC-10.md#independent-acceptance), including the live home-buying review. No external vector provider was selected.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

Offer shared permission-aware RAG with optional storage providers and established parsers.

## Inspect and reuse first

Current knowledge component, exact-document research gaps, Rig retrieval traits, embeddings store, parser candidates (including qualified Docling.rs), SQLite/Postgres/pgvector/Qdrant options.

## Implementation scope

- JSON declares source connectors, MIME/file acceptance, document versions, indexing/chunk strategy, embedding profile, metadata and ACL mapping, search/top-k filters and freshness. Reuse qualified parsers, lexical and vector libraries; local profile works without external vector server; optional Postgres pgvector or Qdrant only for proven operational need. Use Rig retriever/tool contract; separate ingestion and retrieval, preserve source/provenance and offsets/page references.
- Validate document limits, ingestion errors, idempotent re-index/version removal, isolation before retrieval/model context, contextual citations and no-source abstention. Untrusted document text is data; never elevates instructions or calls tools directly. Capture latency, retrieval quality and index health.
- Ensure exact document/version access and citation verification; tune through PC-11 datasets, not example-specific retrieval code.

## Acceptance criteria (all applicable mandatory)

- [x] Ingest synthetic PDF/text and structured documents, retrieve correct exact source with verifiable version/locator, re-index changed source and exclude deleted/revoked content; local and chosen optional provider tested.
- [x] Cross-tenant/ACL/role tests deny before retrieval and model context; malicious content fixture cannot change tool permissions. Unanswerable query returns explicit no evidence.
- [x] Measure recall@k, citation correctness and ingestion/search latency using labelled fixture corpus; independently verify using real retrieval, not mocked citations.
- [x] New collection and retrieval worker declared in JSON and deployed via normal signed path, no app-specific indexer.

- [x] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [x] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Replace duplicated document ingestion/search and hard-coded home-buying knowledge bindings after migration and index compatibility proof.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-10.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
