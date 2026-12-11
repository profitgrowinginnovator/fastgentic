# PR-21 — Reproducible performance baseline

## Outcome

Make Fastgentic's major operations measurable and identify where startup and execution time are spent before implementing optimizations. Read `README.md` in this pack for reviewed Greentic sources and shared constraints.

## Work

1. Inspect the current checkout, existing benchmark infrastructure and runtime pipeline. Record exact commit and supported platforms. Map definition validation/build, signature verification, engine creation, WASI and host linker setup, route registration, compile/deserialization, instantiation, dispatch, persistence and external operations. Document current caches, their lifetimes and evidence. Do not infer absence from code search alone.
2. Add a Rust-based, repeatable benchmark harness using real signed production paths and fixture definitions. At minimum measure: JSON validate/export and JSON-to-WASM build (including tool startup); host process start to ready; first successful real invocation; warm route registration; compile, cache lookup/loading and instantiation; repeated invocation; deterministic flow execution and durable checkpoint/resume; human task create/complete/resume; system-of-record create/read/query/update; RAG ingestion and retrieval against fixed local data; agent dispatch with deterministic stub and optional live provider; MCP calls through an actual local protocol fixture and A2A request/status; CLI and HTTP/SDK call overhead where supported. Use real repository examples, such as invoice and travel, plus a small fixed no-op/control component. Record an explicit unsupported/not-applicable outcome when a capability is genuinely absent; do not fabricate it or force irrelevant data.
3. Instrument individual phases using low-overhead timings and bounded-cardinality cache metrics, with secrets and raw sensitive data excluded. Measure disabled vs enabled instrumentation overhead. Avoid impacting the public API or exposing sensitive inspection data.
4. Compare these precisely defined modes: (a) clean disk/cache process cold with real compilation, (b) new process with a verified compatible persistent cache and OS page-cache state described, (c) already running host with empty process-level component state, (d) warmed running host, and (e) restart/resume. A cold container or VM must not be labelled measured without a real test. Note toolchain build/package time separately. Include parallel requests at 1, moderate and stress concurrency, throughput and error counts.
5. Record p50/p95/p99, min/max, sample counts and variance or confidence intervals, time to first result, memory/RSS, CPU, cache/artifact size, load/compile counters and relevant resource exhaustion. Specify iteration counts, warmup, fixture sizes, OS, CPU/ISA, memory, runtime version/config and cache state. Include reproducible commands, machine-readable output and a readable baseline.
6. Rank bottlenecks by measured impact, including host vs guest vs external dependencies. Identify startup, hot-path and contention candidates; establish explicit proposed targets. Treat low single-digit millisecond warm local invocation as an aspirational goal for a simple representative local path, not an unconditional acceptance threshold. Specify the exact boundary, workload and hardware; do not conflate with process cold start, compilation or external LLM latency.

## Acceptance

- Harness runs locally with the documented command and reports each operation or an honest reason it cannot run. It measures real host, signature and component paths with correctness checks.
- Repeated baseline runs report uncertainty and useful breakdowns. A simple warmed local result and a representative durable result are both reported, including first-run and cold-cache costs.
- A checked-in baseline and ranked bottleneck report identify reproducible before measurements for PR-22–24 and include hardware and environment details.
- Automated smoke checks validate benchmark scenarios and output shape; no noisy shared-runner absolute time is used as a universal hard gate. Production Rust only. Report failures and limitations honestly.
