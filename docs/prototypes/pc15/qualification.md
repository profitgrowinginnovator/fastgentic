# Prototype qualification · 22 December 2026

The requested review uses the unmodified Fastgentic webchat and SDK server. The four JSON documents are the entire prototype source. This is a local review of presentation and interaction, pending the owner's design decision. Product implementation, release, SQL conversion and retirement have not started.

## Exact environment

Apple M3, macOS arm64. Fastgentic development installation from the PC-14 worktree, shared with the prototype at base `3de24f8`. The CLI was built after lifecycle integration. The SQLite guest comes from the PC-13 signed-test prerequisites at `b83f070`. No component source or workspace lock changes separate those two revisions. The stock profile's SQLite SHA-256 was `d86990d954d582dcf26f3c210d6eacee35a72989164a87723625f2e1efd472d6`. The isolated profile uses the same provider's execution-history feature. The local combined profile is a qualification input. The distributed installer has not been changed.

| Artifact | SHA-256 |
| --- | --- |
| CLI | `c3dee2fa34a8b52ab2b87c397387c6c8a76ab775126432f367dddfa6fe69e965` |
| Compiler | `789d62dd6e067c6234a2681b37afbfc5fd88ba0be3c918301342b7908f5ccf7c` |
| SQLite provider before stripping | `e8529537692e95650f58a8f238a45314c6f72b83522f870a196dcf178a38a66a` |
| SQLite provider after stripping | `3211be6f1b44a9d0903509686c1cda1fcd9c97e3f769abf0251d36f78d515057` |
| Infrastructure | `82137d6e97e774198fc1b61eed883cb38bbe0513a7ee7a794c95178847bfa314` |
| Shared webchat app.js | `58984c781391db8d41a64992cad2e44841264ac1da5ef792fd2940fe810796e0` |
| Shared app.css | `397c155d2ef6d79e9c632b11b550531fd3e3d4b60f03252b45e0c6c92391dddf` |
| Signed index component | `587b388eaaaf02556e2266d9d470af15d6468f65650fd9130b1c7b3f59c98943` |
| Signed invoice component | `8f1a07e221f0436b4bd8f5e34fbc3fa7a57faa0e5b3fac509d964a85b754b6d8` |
| Signed onboarding component | `c52c0300af51ffb4553a9483a7b6cd54e77dcc2bc1f43d332000b1440b5a3c1d` |

## Reproduction notes

Use the qualified WASI P3 toolchain from the PC-13 evidence and an isolated local Fastgentic installation with the reviewed registry and tools. The following is the equivalent clean procedure. The actual run reused the verified history-enabled provider, stripped it with wasm-tools 1.264.0 and composed the infrastructure with the CLI. The original SDK assets and local development key were retained when rebuilding the final three definitions in a fresh private state directory. Do not replace the provider in a shared installation.

```sh
export CARGO_TARGET_DIR="$PWD/target/pc15-guests"
python3 scripts/cargo-v4.py build --offline --locked --release -j 2 --target wasm32-wasip3 -p fastgentic-sqlite-provider --bin sqlite-provider --features execution-history
export F="$PWD/target/history-install/bin/fastgentic" SDK="$PWD/sdk"
L="$PWD/target/history-install/libexec/fastgentic"
"$L/tools/wasm-tools-1.264.0-aarch64-macos/wasm-tools" strip "$CARGO_TARGET_DIR/wasm32-wasip3/release/sqlite-provider.wasm" -o "$L/sqlite.wasm"
d="$PWD/docs/prototypes/pc15"
npm run build --prefix sdk
node "$SDK/embed/build-workspace.mjs" "$d/workspace.json" target/web
umask 077
"$F" init target/edition
(
  cd target/edition
  "$F" build infrastructure.json -o history.wasm
  for app in review invoice onboarding
  do
    "$F" build "$d/$app.json" -o "$app.wasm"
  done
)
```

The shared SDK profile uses an unprivileged default actor, an invited operator with only the ten invoke scopes, the detail conversation scope and the eight decision delivery scopes, and a separate execution-store identity. These commands assemble the local bindings from the CLI's signed route files. They create no domain service or application code. Keep all generated credentials outside source control.

```sh
set -eu
cd target/edition
mkdir -p historystate
jq -s 'add' review.routes.json invoice.routes.json onboarding.routes.json > aliases.json
for cap in $(jq -r 'keys[]' aliases.json); do jq --arg name "$cap" '.[$name]' aliases.json > "$cap.signed.json"; done
jq '{actor:"operator",workspace_deployment:"deployment.json",public:(to_entries|map(.key as $id|.value.manifest|fromjson|{key:(.contract|split("@")[0]),value:[$id,.contract]})|from_entries)}' aliases.json > profile.json
jq --arg root "$PWD/" --slurpfile trust .fastgentic/trust.json --slurpfile policy "$(dirname "$F")/../libexec/fastgentic/resource-policy.json" --slurpfile tasks ../../docs/prototypes/pc15/workspace.json '
{identities:{operator:{actor:"operator",tenant:"local",scopes:[]},alex_morgan:{actor:"alex_morgan",tenant:"local",scopes:((keys|map("invoke:"+.))+["conversation:detail"]+($tasks[0].detail.tasks|map("deliver:decide_"+.capability)))},store:{actor:"store",tenant:"local",scopes:["invoke:execution-store","execution-store.manage","fs:state"]}},
 routes:((to_entries|map({key:.key,value:{component:($root+(.value.manifest|fromjson|.contract|split(".")[0])+".wasm"),release:($root+.key+".signed.json")}})|from_entries)+{"execution-store":{component:($root+"history.wasm"),release:($root+"history.release.json"),infrastructure:true,files:[{scope:"fs:state",path:($root+"historystate"),guest_path:"/data",read_only:false}]}}),
 trust_roots:$trust[0],resource_policy:$policy[0],execution_limits:{deadline_ms:60000,fuel:200000000,dispatch_depth:8},execution_store:{identity:"store",route:"execution-store",contract:"local.execution-store@1",policy_ref:"local"}}' aliases.json > deployment.json
if [ ! -f invitation ]; then openssl rand -hex 32 | tr -d '\n' >invitation; fi
{ printf 'Bearer '; cat invitation; } | shasum -a 256 | awk '{print $1}' | jq -R '{alex_morgan:.}' > principals.json
cd ../..
"$F" sdk serve target/edition --port 49415 --token-file target/operator --web-assets target/web --principal-digests target/edition/principals.json
```

## Browser checks

The test client uses browser controls and reads outcomes. It never supplies a business decision server, intercepts HTTP traffic or modifies the UI. Run the saved browser test from the separate prototype worktree with the SDK installation and local browser cache available.

```sh
cd /private/tmp/fastgentic-pc15-webchat
export SDK="/private/tmp/fastgentic-pc14-6edae1b/sdk"
node target/verify.cjs
```

Used Node 24.18.0 and Playwright with the installed arm64 Chromium headless shell build 1255. The default expected shell build 1228 was absent. The first login failed because the local invitation digest was calculated without the Bearer prefix. Correcting that configuration allowed login. The original multi-step entry failed to open because the response was runnable. An intermediate, larger definition failed sandbox lowering. The final index uses three CEL bindings in one step and projects a single bounded request into the eight task offers. The original packaged execution store then failed both journal endpoints. Enabling the existing history feature resolved the journal errors. Final browser tests ran after all of these corrections.

The initial review does not claim independent install, migration parity, production readiness, live inference, a paid integration, role separation, or final visual acceptance.
