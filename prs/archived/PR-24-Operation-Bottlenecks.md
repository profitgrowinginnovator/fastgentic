# PR-24 — Optimize measured operation bottlenecks and prevent regressions

## Outcome

Use the PR-21 harness after PR-22/23 to find and improve significant bottlenecks across Fastgentic's main operations, not just startup. Work in generic platform code where applicable, preserving correctness, safety and the existing interfaces.

## Work

1. Rerun the full benchmark matrix on the same environment with matched workload, cache modes, sample sizes and instrumentation. Produce a ranked profile showing absolute impact and uncertainty for CPU, allocation, lock contention, disk, persistence, signing/hash verification, serialization and external I/O.
2. Define 'significant' from observed results rather than guessing: prioritize any confirmed hotspot responsible for at least 10% of measured Fastgentic-controlled p95 latency or CPU in a representative workload, or any regression of at least 10% with evidence outside measurement noise. Also prioritize resource exhaustion or concurrency bottlenecks that prevent the supported workload. State any case that cannot be improved safely and why.
3. Implement and verify the highest-impact justified improvements across applicable startup, deterministic flow/dispatch, checkpoint and resume, records, human task lifecycle, knowledge retrieval, agent/tool dispatch, MCP/A2A and developer-facing compile/invoke operations. Candidate techniques include reducing redundant work, bounded caches, safe batching, prepared statements, avoiding excessive copies, connection reuse and concurrency control. Choose by measurement, not assumption. Do not skip cryptographic validation, cache authorization decisions across expiry/revocation, share tenant state, weaken limits, or change exactly-once semantics.
4. Measure the result for each optimization individually where practicable and cumulatively. Include real correctness checks and separate local framework work from database/network/model latency. Report p50/p95/p99, throughput, error rate, memory and CPU, cache costs and cold/warm differences. Call out regressions and trade-offs. If an improvement is insignificant or regresses a meaningful workload, remove it or justify the trade-off.
5. Add a repeatable performance regression workflow: benchmark artifact outputs and trend comparison against baseline, with hardware/environment info and noise-aware statistical criteria. Use a controlled runner for enforced percentage thresholds where available; on shared CI provide informational or relative checks with enough repetitions and avoid false hard failures. If no controlled runner exists, document the limitation and give an actionable local comparison command. Functional smoke tests still gate ordinary CI.
6. Update docs with performance methodology, targets tied to explicit environment and boundaries, observed results, cache and warmup controls, tuning, troubleshooting and reproducible commands. Keep measured values separate from future goals and avoid implying that external LLM/network calls inherit local invocation latency.

## Acceptance

- Relevant main-operation benchmarks have before/after results or explicit evidence-based non-applicability, and significant controllable bottlenecks have either been improved or documented as unresolved with evidence and a concrete follow-up.
- Optimizations demonstrate measurable benefit beyond noise, without unacceptable regressions or weakened security. Re-run signatures/revocation, tenant isolation, resource budgets, durable resume, cancellation, reentrant and concurrent dispatch tests.
- Automated, reproducible regression reporting exists, with enforced gates only when environment supports defensible thresholds. No invented timings or universal startup guarantees.
