# Restoring work after sign-out

For the signed practice workspace, the server profile maps each opted-in internal route to an immutable assignment field. For example, `"assignment_keys": {"match":"case_id"}` pins one execution to the tenant, actor, route, contract and assignment. The webchat task declares `"restoreAssignment":true`. Use a new reference for genuinely new work. An identical reference with different inputs fails. Routes outside the mapping keep normal invocation semantics.

On opening the desk, the SDK requests `POST /assignment/{application}.{capability}` with the same input as an invocation. The authorized lookup returns a saved receipt or JSON null. The client reconciles the current authorized presentation and revision before displaying a saved stage. No row action runs on list load. The signed store remains the source of truth. Signing out clears the browser session. A different participant has a separate assignment history.

This is a bounded snapshot of eight synthetic cases. It does not subscribe to another person's changes, transfer ownership or grant shared claim rights. Never repurpose an actor identifier. Keep the same deployment, release artifacts, identity bindings and writable execution store to resume. After a release change, verify pinned recovery before retiring an assignment mapping. Disabling the mapping while the old rows remain actionable risks duplicate work.

## Reproduce the local exercise

Use an isolated checkout and synthetic data. Use a private copy of the qualified installation at `target/history-install`. Follow [the history-enabled build steps](qualification.md) to rebuild and strip the SQLite provider from this revision before initializing the profile. The previous provider lacks optional reads. Use the CLI from this revision, Node 24 and installed SDK dependencies. This private test fixture uses two participant invitations and no real data. Keep all keys, invitations and databases outside evidence.

```sh
cargo build --release --offline --locked -p fastgentic --bin fastgentic
set -eu
umask 077
test ! -e target/durable
mkdir -p target/pc15
F="$PWD"/target/history-install/bin/fastgentic
"$F" init target/durable
(cd target/durable && "$F" build infrastructure.json -o history.wasm)
npm run build --prefix sdk
mode=durable
d="$PWD/docs/prototypes/pc15"
(cd "target/$mode"
for app in review invoice onboarding; do "$F" build "$d/$app.json" -o "$app.wasm" >"$app-build.log" 2>&1 || { tail -c 750 "$app-build.log"; exit 1; }; done
jq -s 'add' review.routes.json invoice.routes.json onboarding.routes.json > aliases.json
for cap in $(jq -r 'keys[]' aliases.json); do jq --arg name "$cap" '.[$name]' aliases.json > "$cap.signed.json"; done
jq --slurpfile desk "$d/workspace.json" '{assignment_keys:($desk[0].detail.tasks|map({key:.capability,value:"case_id"})|from_entries),actor:"operator",workspace_deployment:"deployment.json",public:(to_entries|map(.key as $id|.value.manifest|fromjson|{key:(.contract|split("@")[0]),value:[$id,.contract]})|from_entries)}' aliases.json > profile.json
jq --arg root "$PWD/" --slurpfile trust .fastgentic/trust.json --slurpfile policy "$(dirname "$F")/../libexec/fastgentic/resource-policy.json" --slurpfile invoice "$d/invoice.json" --slurpfile onboarding "$d/onboarding.json" '{identities:{operator:{actor:"operator",tenant:"local",scopes:[]},alex_morgan:{actor:"alex_morgan",tenant:"local",scopes:((keys|map("invoke:"+.))+["conversation:detail"]+([($invoice[0],$onboarding[0])|.actions[].execution_event.subscription|"deliver:"+.]|unique))},store:{actor:"store",tenant:"local",scopes:["invoke:execution-store","execution-store.manage","fs:state"]}},routes:((to_entries|map({key:.key,value:{component:($root+(.value.manifest|fromjson|.contract|split(".")[0])+".wasm"),release:($root+.key+".signed.json")}})|from_entries)+{"execution-store":{component:($root+"history.wasm"),release:($root+"history.release.json"),infrastructure:true,files:[{scope:"fs:state",path:($root+"historystate"),guest_path:"/data",read_only:false}]}}),trust_roots:$trust[0],resource_policy:$policy[0],execution_limits:{deadline_ms:60000,fuel:200000000,dispatch_depth:8},execution_store:{identity:"store",route:"execution-store",contract:"local.execution-store@1",policy_ref:"local"}}' aliases.json >deployment.json
jq '.identities.mina_lee = (.identities.alex_morgan | .actor = "mina_lee")' deployment.json > participants.json
mv participants.json deployment.json
mkdir -p historystate
if [ ! -f invitation ]; then openssl rand -hex 32 | tr -d '\n' >invitation; fi
{ printf 'Bearer '; cat invitation; } | shasum -a 256 | awk '{print $1}' | jq -R '{alex_morgan:.}' > principals.json
openssl rand -hex 32 | tr -d '\n' >second-invitation
{ printf 'Bearer '; cat second-invitation; } | shasum -a 256 | awk '{print $1}' | jq -R '{mina_lee:.}' > second.json
jq -s 'add' principals.json second.json > participants.json
mv participants.json principals.json
mkdir -m 700 invitations
cp invitation invitations/alex_morgan
cp second-invitation invitations/mina_lee
chmod 600 invitations/*
shasum -a 256 *.wasm)


node sdk/embed/build-workspace.mjs "$d/workspace.json" "target/web-$mode"
target/release/fastgentic sdk serve target/durable --port 49422 --web-assets target/web-durable --principal-digests target/durable/principals.json --token-file target/pc15/operator
```

In a separate terminal with Chromium available to Playwright, run the first check. Stop the server, restart it against the same profile with a fresh operator token file and run the second check.

```sh
STAGE=start node sdk/tests/durable-workspace.mjs
# Restart between these two checks
STAGE=resume node sdk/tests/durable-workspace.mjs
```

The first check advanced Northbank to payment scheduling and Noor to identity checks. Both stages survived sign-out. The second participant saw untouched work. After restart the first participant scheduled payment and confirmed identity and address. Both outcomes survived another login.

## Restore a private backup

Stop writes before comparison. The test reuses exactly the signed assets from the source and changes only the execution-store mount. Do not serve the copy as an authoritative deployment.

```sh
set -eu
umask 077
mkdir target/restore
mkdir target/restore/historystate
src=target/durable/historystate/executions.sqlite
dest=target/restore/historystate/executions.sqlite
sqlite3 -readonly "$src" ".backup '$dest'"
for db in "$src" "$dest"; do
  sqlite3 -readonly "$db" 'PRAGMA integrity_check; PRAGMA foreign_key_check; SELECT count(*) FROM executions;SELECT count(*) FROM execution_audit;SELECT count(*) FROM events;'
  sqlite3 -readonly "$db" .dump | shasum -a 256
done
cmp <(sqlite3 -readonly "$src" .dump) <(sqlite3 -readonly "$dest" .dump)
cp target/durable/profile.json target/restore/profile.json
jq --arg restored "$PWD/target/restore/historystate" '.routes["execution-store"].files[0].path=$restored' target/durable/deployment.json > target/restore/deployment.json
target/release/fastgentic sdk serve target/restore --port 49423 --web-assets target/web-durable --principal-digests target/durable/principals.json --token-file target/pc15/restored-operator
# From the other terminal
DESK_PORT=49423 STAGE=verify node sdk/tests/durable-workspace.mjs
```

Both integrity and foreign-key checks passed. The [dump hashes](history/backup.log) matched across 13 executions, 92 audit rows and five events before opening the copy. The browser recovered both receipts without invoking a case. Six [visual checks](history/results.json) at 1440, 390 and 320 pixels in both themes showed no overflow, unstable screenshot pairs or automated WCAG A/AA issues in the tested state. See the [desktop](history/history-restored-1440-light.png), [phone](history/history-restored-390-dark.png) and [component digests](history/artifacts.sha256). A local backup round trip does not complete the legacy schema migration or final visual review.

## Independent decision paths and upgrade behavior

The first persistent browser pass exercised all branches. Two of 82 pixel pairs differed on focused evidence fields. The test now tabs from those fields and checks focus before comparing images. The [rerun](history/branches.json) passed 82 of 82 pairs, including desktop and mobile states. Compare [the first results](history/branches-first.json). The [browser log](history/recheck.txt) covers 16 choices, eight follow-up paths and the recovery exercises. Each mutually exclusive rehearsal uses its own synthetic identity.

The upgrade test restored the earlier history-enabled fixture into a separate profile with the same three business component digests and the updated provider. [The integrated CLI](history/combined-browser.log) also recovered the saved results from the new store without invoking any case. With an older provider the lookup failed closed with [HTTP 422 and zero starts](history/previous-provider.log). The first error-state check used an exact text locator that omitted the Retry control in the alert. Checking the alert and button separately passed.

For the full browser suite, prepare a fresh private profile with the same release inputs and an empty store. Give the third synthetic participant a distinct actor and invitation using the same scope template. Use these arguments in order, keeping the three invitation files private.

```sh
node sdk/tests/review-desk.mjs http://127.0.0.1:49427 target/resumable/invitation target/a11y/node_modules/axe-core/axe.min.js target/pc15/final-choices target/resumable/second-invitation target/branches/recovery
```

## Final RecordTable check

A restored payment status exposed a wrapped Actions label on desktop.
The shared table now reserves enough room for the label and chevron.
The browser regression checks text line count and clipping on visible row
controls. [All 82 pairs](history/final-branches.json) passed again using the
integrated CLI with the [final webchat assets](history/artifacts.sha256).
The [six restored-state checks](history/results.json) also passed. The
previous combined assets are identified in [the earlier manifest](history/pre-layout.sha256).
The restored mobile and desktop links above show the final rendering.
Human visual acceptance is still required.
