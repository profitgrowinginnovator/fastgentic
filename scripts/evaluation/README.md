# Evaluate a business outcome

Use a signed workflow to check what changed in the business record. Use the local judge separately to measure whether a description would help a customer. The judge has no tools, record access or vote in a release decision.

This is an isolated developer tool. Run commands from the repository root in a trusted checkout with synthetic records. Use a new report directory for every run. Keep databases and test credentials outside the reports. The isolated lockfile uses the qualified Rig toolchain because the current Rig crates require a newer compiler than the platform's Rust 1.97.0.

## Reproduce the offline gate

```sh
export CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
manifest=scripts/evaluation/Cargo.toml
cargo +nightly-2026-12-05 fetch --locked --manifest-path "$manifest"
cargo +nightly-2026-12-05 test --locked --offline --manifest-path "$manifest" --target-dir target/eval11
cargo +nightly-2026-12-05 build --locked --offline --manifest-path "$manifest" --target-dir target/eval11
runner=target/eval11/debug/fastgentic-evaluation
"$runner" fixture scripts/evaluation/work.json target/control scripts/evaluation/fixture.json
```

[work.json](work.json) describes two exact decisions. A £625,000 sale requires two reviewers, approval and release. The 15% discount has one reviewer, a rejection and no release. The scale is 100 for both pence and basis points. Integer multiplication is checked. A change of one penny, a second terminal event or a missing reviewer fails the gate. The fixture command checks the scorer using static observations and cannot establish signed runtime behavior.

## Evaluate the signed applications

Prepare the PC-09 [signed work driver and registry](../../docs/evidence/PR-PC-09.md) and its pinned SQLite execution-store guest. Use an absolute P3_DEV_ROOT pointing to the qualified tools. The driver also needs sqlite3 on PATH. Build it from this checkout and run it under the evaluator.

```sh
export WORK_BUILD=target/work9review REGISTRY="$PWD/target/reg8"
cargo test --locked --offline -p fastgentic-compiler --test flow_rules --no-run --message-format=json >target/flow-build.jsonl
driver=$(jq -r 'select(.executable!=null and .target.name=="flow_rules")|.executable' target/flow-build.jsonl)
"$runner" signed scripts/evaluation/work.json target/signed-baseline "$driver"
"$runner" signed scripts/evaluation/work.json target/signed-candidate "$driver"
"$runner" compare target/signed-baseline target/signed-candidate
```

Every repetition starts a fresh driver that compiles and executes both applications. Batch latency includes compilation, timers, a restart and both reviews. The adapter reads the execution and workforce databases after the driver exits. The signed application digest, policy, amount, tenant, reviewer count, recorded decision, release flag, distinct effect receipts and terminal event must agree. The driver also races duplicate submissions. The observed values are compared with the expected values by Rig. Failed trials never earn partial credit.

The JSON definition selects fields and expectations. The test driver supplies trusted inputs and roles. Add other work-item applications to the driver before listing them in the plan. Protocol-specific scenarios use existing Rust tests. A dataset cannot select arbitrary shell commands. Only pass operator-built binaries and paths from a trusted checkout.

## Protocol and model qualification

Build the named Rust test executables below. Keep the resulting path files local. Each contains one absolute path to a trusted libtest executable.

```sh
mkdir -p target/probes11
build_evaluation_driver() {
  local name=$1
  shift
  cargo test --offline --locked --no-run --message-format=json "$@" >"target/probes11/$name.jsonl" || return 1
  jq -r 'select(.executable!=null and .profile.test==true)|.executable' "target/probes11/$name.jsonl" >"target/probes11/$name.path"
  test "$(wc -l <"target/probes11/$name.path")" -eq 1
}
build_evaluation_driver signed -p fastgentic-provider-contracts --test signed_model
build_evaluation_driver policy -p fastgentic-provider-contracts --lib
build_evaluation_driver events -p fastgentic-events --lib
build_evaluation_driver human -p fastgentic-sqlite-provider --features audited-workforce --bin sqlite-provider
build_evaluation_driver timeout --manifest-path spikes/rig-p3/Cargo.toml --features signed-database --test native_protocol
```

Prepare the [model bindings](../../docs/evidence/PR-PC-08.md) and [collection registry](../../examples/knowledge/README.md). Use the installed CLI with its matching tools for collection builds. The acquisition of models, WASM guests and the toolchain is separate from the test. No test requires an external model endpoint.

```sh
export FASTGENTIC_MODEL_GUESTS="$PWD/target/build8/wasm32-wasip3/release"
export FASTGENTIC_CONFIG_STORE_WASM="$FASTGENTIC_MODEL_GUESTS/sqlite-provider.wasm"
export FASTGENTIC_TEST_CLI="$PWD/target/pc08-install/binroot/bin/fastgentic"
export FASTGENTIC_COMPILER="$PWD/target/debug/fastgentic-compiler"
export FASTGENTIC_RIG_ADAPTER="$PWD/spikes/rig-workers/target/debug/rig-adapter"
export FASTGENTIC_COLLECTION_REGISTRY="$PWD/target/k10reg"
export FASTGENTIC_DECISION_REGISTRY="$PWD/target/reg8"
"$runner" protocol scripts/evaluation/protocol.json target/protocol-result target/probes11
```

The protocol suite combines real event journals, SQLite and signed retrieval with synthetic loopback providers. It tests deadline handling, journal recovery and redelivery, malformed tool payloads, stale decisions and current citations. The embedding vectors are synthetic. The reported retrieval score covers the labelled examples only.

### Opt in to local inference

Run only with the pinned local models already installed. The signed decision test uses the development CLI for scoped configuration. The separate calibration command runs three synthetic answer samples through Rig's LlmJudge. Only the loopback Ollama daemon on port 11434 is supported. Neither mode accepts a paid provider.

```sh
export FASTGENTIC_TEST_CLI="$PWD/target/debug/fastgentic"
"$runner" local scripts/evaluation/local.json target/model-result target/probes11
"$runner" calibrate scripts/evaluation/rubric.json target/judge-result
```

The model suite reports agreement between the chat proposal and the authorized decision separately. Only the authorized result can route work. The model suite records usage for the signed worker's final answer. It does not estimate unreported provider usage. The calibration suite records judge tokens, total duration and population variance for each answer. The owner confirmed the three labels on 21 December 2026. A score of at least 0.8 is a positive rating. Both repetitions must agree with the human label for every sample. This small set checks calibration on one question. It cannot establish general model quality.

## Review the evidence

The process exits nonzero on a failed assertion or configuration error. Read report.json first. Each business or protocol trial references a redacted trace by relative filename and SHA-256. A missing or edited trace, changed mode or different dataset invalidates comparison. For a rebuilt app, compare permits a changed application digest when the normalized scenario, provider, repetitions and expectations remain identical. Compare only trusted reports. A checksum can detect accidental changes and does not authenticate their author. Keep raw records in the private rehearsal directory for independent inspection. Never commit a token, provider response or business record.
