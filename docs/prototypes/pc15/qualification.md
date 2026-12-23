# Prototype qualification · 22 December 2026

This local review uses shared Fastgentic webchat code at `f8d60cec6282c0356561cc3bda07734b3f39e0af49460ce34699d69ee8b11a9f` and the standard SDK server. Four JSON files supply the application behaviour, catalogue composition and bindings. The reusable webchat changes are separate from the signed definitions. The operator-controlled deployment and SQL migration are outside this qualification.

The following commands describe the historical session-only fixture at its recorded revision. That fixture used the pre-restoration workspace and profile together. For current JSON, follow [the durable profile](durable.md). Enabling restore on the new task bindings requires the matching assignment profile and provider.

## Exact environment

Apple M3, macOS arm64. Fastgentic development installation from the PC-14 worktree, shared with the prototype at base `3de24f8`. The CLI was built after lifecycle integration. The SQLite guest comes from the PC-13 signed-test prerequisites at `b83f070`. No component source or workspace lock changes separate those two revisions. The stock profile's SQLite SHA-256 was `d86990d954d582dcf26f3c210d6eacee35a72989164a87723625f2e1efd472d6`. The isolated profile uses the same provider's execution-history feature. The local combined profile is a qualification input. The distributed installer has not been changed.

| Artifact | SHA-256 |
| --- | --- |
| Local demo CLI at `9e7b032` | `8734ba9953cd30503201edd013eb827194eb7e79a07047f76d165c2f41bfcc11` |
| SDK server used for the main browser run | `c3dee2fa34a8b52ab2b87c397387c6c8a76ab775126432f367dddfa6fe69e965` |
| Compiler | `789d62dd6e067c6234a2681b37afbfc5fd88ba0be3c918301342b7908f5ccf7c` |
| SQLite provider before stripping | `e8529537692e95650f58a8f238a45314c6f72b83522f870a196dcf178a38a66a` |
| SQLite provider after stripping | `3211be6f1b44a9d0903509686c1cda1fcd9c97e3f769abf0251d36f78d515057` |
| Infrastructure | `82137d6e97e774198fc1b61eed883cb38bbe0513a7ee7a794c95178847bfa314` |
| Shared webchat app.js | `d5481363a6ba1fbee86ad5b538f3a5b46035a5d015972b4c2c5779dc77609356` |
| Shared app.css | `6f6c0d031822c105b6c3740527f480831184122cabcb25846af442f09feee377` |
| Signed index component | `1601627ce1bc1db6ea4a852f4ea822eb7a4dd1624ddb4edc4f943159cb8ac548` |
| Local workspace HTML | `5bb9077a0114cc7ad7380f82f16008d0174d67d8e64d24ef87d33fc8b22d9a9b` |
| Supplied logo | `518e817229b2ce458068d57b98a6f74d1f37869e213eb4d3051e637e86267e5f` |
| Signed invoice component | `49902ecc35f71666141470b4e41a13f925bf60e07ea3d3882b80441d7aec0639` |
| Signed onboarding component | `0502f54557c188df801f17d81ca0b95abf3094d87990116fee86e8573e0fb74f` |

## Reproduction notes

Use the qualified WASI P3 toolchain from the PC-13 evidence and an isolated local Fastgentic installation with the reviewed registry and tools. The following is the equivalent clean procedure. The actual run reused the verified history-enabled provider, stripped it with wasm-tools 1.264.0 and composed the infrastructure with the CLI. The local development key was retained when rebuilding the final three definitions in a fresh private state directory. Do not replace the provider in a shared installation.

```sh
cargo build --release --locked -p fastgentic --bin fastgentic
export CARGO_TARGET_DIR="$PWD/target/pc15-guests"
python3 scripts/cargo-v4.py build --offline --locked --release -j 2 --target wasm32-wasip3 -p fastgentic-sqlite-provider --bin sqlite-provider --features execution-history
export F="$PWD/target/history-install/bin/fastgentic" SDK="$PWD/sdk"
L="$PWD/target/history-install/libexec/fastgentic"
"$L/tools/wasm-tools-1.264.0-aarch64-macos/wasm-tools" strip "$CARGO_TARGET_DIR/wasm32-wasip3/release/sqlite-provider.wasm" -o "$L/sqlite.wasm"
d="$PWD/docs/prototypes/pc15"
npm run build --prefix sdk
node "$SDK/embed/build-workspace.mjs" "$d/workspace.json" target/step-web
umask 077
"$F" init target/steps
(
  cd target/steps
  "$F" build infrastructure.json -o history.wasm
  for app in review invoice onboarding
  do
    "$F" build "$d/$app.json" -o "$app.wasm"
  done
)
```

The shared SDK profile uses an unprivileged default actor, a participant with ten invoke scopes, one detail conversation scope and sixteen decision delivery scopes, and a separate execution-store identity. These commands assemble the local bindings from the CLI's signed route files. They create no domain service or application code. Keep all generated credentials outside source control.

```sh
set -eu
umask 077
cd target/steps
mkdir -p historystate
jq -s 'add' review.routes.json invoice.routes.json onboarding.routes.json > aliases.json
for cap in $(jq -r 'keys[]' aliases.json); do jq --arg name "$cap" '.[$name]' aliases.json > "$cap.signed.json"; done
jq '{actor:"operator",workspace_deployment:"deployment.json",public:(to_entries|map(.key as $id|.value.manifest|fromjson|{key:(.contract|split("@")[0]),value:[$id,.contract]})|from_entries)}' aliases.json > profile.json
jq --arg root "$PWD/" --slurpfile trust .fastgentic/trust.json --slurpfile policy "$(dirname "$F")/../libexec/fastgentic/resource-policy.json" --slurpfile invoice ../../docs/prototypes/pc15/invoice.json --slurpfile onboarding ../../docs/prototypes/pc15/onboarding.json '
{identities:{operator:{actor:"operator",tenant:"local",scopes:[]},alex_morgan:{actor:"alex_morgan",tenant:"local",scopes:((keys|map("invoke:"+.))+["conversation:detail"]+([($invoice[0],$onboarding[0])|.actions[].execution_event.subscription|"deliver:"+.]|unique))},store:{actor:"store",tenant:"local",scopes:["invoke:execution-store","execution-store.manage","fs:state"]}},
 routes:((to_entries|map({key:.key,value:{component:($root+(.value.manifest|fromjson|.contract|split(".")[0])+".wasm"),release:($root+.key+".signed.json")}})|from_entries)+{"execution-store":{component:($root+"history.wasm"),release:($root+"history.release.json"),infrastructure:true,files:[{scope:"fs:state",path:($root+"historystate"),guest_path:"/data",read_only:false}]}}),
 trust_roots:$trust[0],resource_policy:$policy[0],execution_limits:{deadline_ms:60000,fuel:200000000,dispatch_depth:8},execution_store:{identity:"store",route:"execution-store",contract:"local.execution-store@1",policy_ref:"local"}}' aliases.json > deployment.json
if [ ! -f invitation ]; then openssl rand -hex 32 | tr -d '\n' >invitation; fi
{ printf 'Bearer '; cat invitation; } | shasum -a 256 | awk '{print $1}' | jq -R '{alex_morgan:.}' > principals.json
cd ../..
"$F" sdk serve target/steps --port 49416 --token-file target/operator --web-assets target/step-web --principal-digests target/steps/principals.json
```

The review session used the history-enabled SDK server above. To use the current local launcher instead, stop that process before starting a new one with the following command. Use the printed URL in the tests and paste the printed invite code into the webchat. Keep the profile private and give the launcher only trusted local web assets. The launcher does not grant additional permissions.

```sh
target/release/fastgentic demo run target/steps --local-webchat target/step-web
```

## Browser checks

The test client uses browser controls and reads outcomes. It drops one presentation read after a real identity decision to exercise recovery, without supplying any synthetic response. It also tests offline retry and never simulates action delivery. Run the saved browser test from the separate prototype worktree with the SDK installation and local browser cache available.

```sh
cd /private/tmp/fastgentic-pc15-webchat
export CHROMIUM_PATH="$HOME/Library/Caches/ms-playwright/chromium_headless_shell-1255/chrome-headless-shell-mac-arm64/chrome-headless-shell"
npm test --prefix sdk
node sdk/tests/review-desk.mjs http://127.0.0.1:49416 target/steps/invitation target/a11y/node_modules/axe-core/axe.min.js target/final-steps
WORKSPACE_BINDINGS="$PWD/docs/prototypes/pc15/workspace.json" WORKSPACE_SHOTS="$PWD/target/gate-review/screens" node sdk/tests/oidc-browser.mjs
```

Used Node 24.18.0 and Playwright with the installed arm64 Chromium headless shell build 1255. The default expected shell build 1228 was absent. The first login failed because the local invitation digest was calculated without the Bearer prefix. Correcting that configuration allowed login. The original multi-step entry failed to open because the response was runnable. An intermediate, larger definition failed sandbox lowering. The final index uses three CEL bindings in one step and projects a single bounded request into the eight task offers. The original packaged execution store then failed both journal endpoints. Enabling the existing history feature resolved the journal errors. Final browser tests ran after all of these corrections.

The OIDC test runs an independent issuer on an ephemeral loopback HTTPS listener. It issues a real test session and rejects the first business operation. An early mobile check found the denial alert inside a collapsed navigation panel. The current workspace opens that panel on error. The initial inline prototype also retained a rejected request after a network failure. The corrected version keeps the idempotency key for deliberate retries and checks the signed card and row labels before exposing an inline decision.

This review does not claim independent install, migration parity, production readiness, live inference, a paid integration, role separation, or final visual acceptance.

## Follow-up verification

The local launcher and participant guards were checked at
`9e7b032139ecbadd778a987e0873fa2d97b3472cdb91fc77e84c361d8c0f9181`.
The previous change at `f8d60ce` contains the same webchat and case definitions.
This build used Rust 1.97.0 and the existing offline dependency cache with
matching Cargo manifests and lock. All Fastgentic crates used for this launcher
were built from this worktree.

```sh
export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
cargo fmt --all -- --check
cargo build --release --offline --locked -p fastgentic --bin fastgentic
cargo test --locked --offline -p fastgentic --bin fastgentic operations::demo -- --test-threads=1
cargo clippy --offline --locked -p fastgentic --bin fastgentic -- -D warnings
node scripts/orchestration/check-constitution.mjs
python3 scripts/check-native-boundary.py
python3 scripts/pr13/test_security_boundaries.py
python3 scripts/pr13/documentation.py target/checked-install/bin/fastgentic
```

The isolated checked installation combined the current CLI with the same
local libexec tree used for the tests. The [README run](quickstart.txt)
completed in 57.075 seconds. Three CLI tests initially failed when the
sandbox denied local sockets. With local listeners available, [16 tests](cli-tests.txt)
passed and the filter excluded 29. Clippy, formatting, constitution, native
and WIT checks and four security tests passed. The house browser clients
were updated and syntax checked. Their full business workflows were not
rerun. The SDK suite passed 77 tests and both local OIDC fixtures passed.

The debug CLI timed out before opening the review desk in 100 seconds.
The optimized launcher printed a loopback URL and invite code on a private
terminal. With `--json` or piped output, the code was absent. A second
private profile using the same signed inputs and separate state exercised
the CLI with piped output, then opened the desk in Chromium. Payment hold
and identity referral both returned to the correct row. No real payment,
customer verification or delivery took place.

The browser covered both initial choices for each case and eight follow-up
decisions. It deliberately dropped a presentation read after confirming
identity. Reopening recovered the address check. One earlier pair of
ownership screenshots at 1440 px differed without overflow or reported
accessibility issues. The [complete rerun](accessibility.json) passed all
82 pairs. The loading state was captured during the separate CLI check.
The results show stability within each pair. They do not establish parity
with a released product or persistence after a new login.

## Independent review

Historical review at `50f05ff` found that a failed request could leave a row stuck, that late responses could change the selection and that a configuration could map two rows to the same task. The review also found a clipped mobile heading and misaligned secondary actions. The follow-up passed for all eight practice cases at `5717f816`. Recorded SDK tests, local browser captures and accessibility checks were inspected independently. The reviewer did not run a separate installation. No production identity, live queue, customer data migration or final design acceptance is asserted.
