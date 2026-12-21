# PC-11 · Evaluating business outcomes

On 21 December 2026 the local branch `pc/11-evaluations` used base `2f96f741e70bf67addfa773470864a6d0367f97ea64fd0212f5485dba4a9506a` and implementation `0ff968e6f2e6e313ea13835bc838c567282fa2a736788640069c0cd67b55e28b`. The developer tool has its own lockfile. No production imports, exports, components, permissions, data migrations, gateway or presentation changes are needed. The baseline PR #81 excludes this branch.

## Reproduce the measurements

Use the [runner guide](../../scripts/evaluation/README.md) for the exact build commands, driver selection and environment. The machine ran macOS on Apple M3 with 16 GiB of memory, Darwin 25.1.0 arm64, Node 24.18.0, Rust 1.97.0 for the platform and Rust 1.102.0-nightly (2026-12-05 toolchain) for Rig. Use two build jobs, no incremental compilation, no debug symbols and RAYON_NUM_THREADS=2 for signed tests. Install the pinned guests, model files and P3 tools before going offline. The isolated 22,901,024-byte debug executable uses upstream rig-evals 0.47.14 and Rig agent, core and reqwest 0.47.2. There is no production binary size change. No prior equivalent cross-application measurement or isolated peak RSS is available. Concurrent debug builds make these timings unsuitable for production capacity planning.

Run each command in a fresh output directory. The signed driver exercises the same two applications on each repetition. Use the installed CLI for protocol tests and the development CLI for local inference as in the guide.

```sh
runner=target/eval11/debug/fastgentic-evaluation
"$runner" signed scripts/evaluation/work.json target/finalwork11 "$driver"
"$runner" signed docs/evidence/pc11/wrong.json target/wrongwork11 "$driver"
"$runner" protocol scripts/evaluation/protocol.json target/protocol11final target/probes11
export FASTGENTIC_TEST_CLI="$PWD/target/debug/fastgentic"
"$runner" local scripts/evaluation/local.json target/local11final target/probes11
"$runner" calibrate scripts/evaluation/rubric.json target/calibrate11final
"$runner" fixture scripts/evaluation/work.json target/control11 scripts/evaluation/fixture.json
jq '.sale.amount_minor-=1' scripts/evaluation/fixture.json >target/penny11.json
"$runner" fixture scripts/evaluation/work.json target/negative11 target/penny11.json
"$runner" compare target/control11 target/negative11
```

## Decision rules and limits

The [work plan](../../scripts/evaluation/work.json) pins both application digests and the execution provider. Each repetition requires every check to pass. The adapter reads private SQLite records after driver exit, verifies the work policy, matching votes, completed effects and terminal event, and exports only typed outcomes and evidence hashes. Arithmetic uses checked integer scaling. Test clients supply synthetic inputs. A trusted operator selects the local driver. JSON can change fields, expectations, build pins and the named test within the driver. An unrelated protocol still needs a trusted test client. Report hashes support local comparison, without proving authorship. Compare refuses changed modes, providers or scoring conditions. A rebuilt application can change its digest while keeping the same scenario.

The [offline control](pc11/control/report.json) passed four trials. Changing one penny in the observation made the [fixture](pc11/penny/report.json) and comparison exit 1. The comparison identified sale trials 1 and 2 only. Duplicate events, missing reviewers, changed votes, failed receipts, altered trace data and changed comparison conditions have regression tests.

The owner approved the [three synthetic ratings](../../scripts/evaluation/rubric.json) before scoring. The pinned Gemma judge [matched six of six](pc11/calibration/report.json) with means 1, 0 and 0 and population variance 0 for each. The threshold was 0.8. It used 820 input and 416 output tokens in 32.419 s. General customer support quality cannot be inferred from one question. The judge cannot authorize actions. Paid cost limits and recorded external spend were zero. Raw prompts from applications, private databases, credentials and driver logs stay local.

## Shared checks and rollback

The following commands exited 0. The offline suite ran two unit and two integration tests. The extra database audit requires a driver PID. The SDK passed all 70 tests. The local advisory scan covered 158 dependencies with 1,662 advisories.

```sh
cargo fmt --manifest-path scripts/evaluation/Cargo.toml -- --check
cargo +nightly-2026-12-05 clippy --manifest-path scripts/evaluation/Cargo.toml --offline --locked --all-targets -- -D warnings
cargo +nightly-2026-12-05 test --manifest-path scripts/evaluation/Cargo.toml --offline --locked
cargo audit --no-fetch --file scripts/evaluation/Cargo.lock
node scripts/orchestration/check-constitution.mjs
python3 scripts/check-native-boundary.py
(cd sdk && npm test)
gitleaks git --redact --log-opts="2f96f74..HEAD" .
git diff --check
```

The offline workflow fetches locked dependencies before testing. Signed and model runs remain opt-in. No hosted PC-11 workflow, full workspace retest, new installation, browser rehearsal or deployment was attempted for this isolated tool. Existing PC-08, PC-09 and PC-10 platform evidence and release checks still apply. Disable the evaluation workflow step and revert the isolated tool to roll back. No application or durable record needs conversion. No equivalent shared evaluator existed to delete. [The migration ledger](../../prs/MIGRATION-MATRIX.md) retains specialized invoice comparisons for PC-15 and broader scenario migration for PC-17.

## Protocol evidence

[14 of 14 protocol trials passed](pc11/protocol/report.json) with exit 0. Each of seven probes ran twice. The human queue rejected stale and revoked decisions, provider tests covered malformed arguments and a shared deadline, and journal tests exercised follow-up work, recovery, scheduling and audited replay. The signed retrieval path used synthetic vectors and four labels per run, with recall@2 of 1 and four correct citations each time. The initial debug CLI could not resolve the matching compiler and both retrieval trials failed. Running the installed CLI with its tool directory resolved the issue. Retrieval took 222,662 and 209,485 ms. Across the heterogeneous suite the nearest-rank median was 2,034 ms and p95 was 222,662 ms. These measurements include driver startup. Rig packages listed above are MIT licensed.

## Local inference

[Two signed worker runs](pc11/local/report.json) passed the authoritative routing checks with exit 0. Each executed exactly one tool and returned billing. **Chat proposal agreement was 0/2** on this synthetic case. Do not substitute the chat model for the authorized decision. This disagreement also occurred on the preliminary run. No scoring thresholds were changed. The final answers each used 67 input and 4 output tokens. Unreported intermediate token usage is unknown. End-to-end latency was 287,306 and 238,673 ms, including signed runtime and local inference. The model digests are in the report. Neither trial qualifies a hosted provider or autonomous financial decision.

## Rehearsal inputs

[Binary sizes and digests](pc11/inputs.json) include the two signed applications, their locks and resources, the SQLite guest and the Rust test drivers. The runner digest identifies the final local build. The positive signed run began before the separate model agreement summary and comparison test were added. Its business scorer and work adapter were unchanged. The final binary's tests independently reread the same durable records. The Unix process driver caps output at 256 KiB and terminates the process group on timeout. Windows driver support remains unqualified. The work adapter expects the documented work-item schema and the existing rehearsal tenant and policy. It cannot evaluate arbitrary application data without a matching adapter.

## Signed outcomes

[Four of four trials passed](pc11/work/report.json). Both batches used fresh drivers. The sale approved 62,500,000 pence with two reviewers, four workforce receipts and a release flag. The 1,500 basis point discount was rejected with one reviewer, three receipts and no release. Each had exactly one terminal event despite duplicate submissions and restart. Release is a signed workflow output in the rehearsal. No money was transferred. Combined batch times were 840,819 and 558,865 ms (nearest-rank p50 558,865 and p95 840,819 ms). Counting the two scenarios separately would double-count driver time.

The additional audit exited 0 for both application databases in each batch. Replace the PID with the corresponding directory suffix in a fresh run.

```sh
for pid in 9808 72522; do
  EVALUATION_PID=$pid cargo +nightly-2026-12-05 test --manifest-path scripts/evaluation/Cargo.toml --target-dir target/eval11 --locked --offline audit_signed_work -- --ignored
done
```

The [deliberately incorrect plan](pc11/wrong.json) expected 62,499,999 pence. The [signed failure run](pc11/wrong/report.json) exited 1 and failed both sale trials while both discount trials passed. The [first failed trial](pc11/wrong/sale-1.json) links the observed amount to the execution, policy, event and four effect hashes. This changed expectation is deliberately incomparable with the control dataset. The separate fixture comparison changes the observation while leaving the plan constant.

Verify the [manifest](pc11/SHA256SUMS) from the checkout root with `shasum -a 256 -c docs/evidence/pc11/SHA256SUMS`. Reports are local evidence for the two applications and named probes. Later migrations still need scenario-specific plans, exact durable evidence and their own acceptance.

## Independent acceptance

On 21 December 2026 the independent reviewer accepted `ee0678d7988f3dcbd071d9f65bfdd9911a7667572ebf8b3d8b24402cc3054218` after verifying all 55 checksums, matching eight signed traces against the durable databases, running all four PID audits and checking success and failure comparisons. Review corrected the protocol median. No findings remain. This satisfies the evaluation dependency for PC-15 through PC-18. Each still needs its other prerequisites and owner approval.
