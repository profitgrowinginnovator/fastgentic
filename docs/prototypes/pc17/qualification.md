# Reproducing the two local design previews

Use a fresh checkout of the prototype branch on macOS. The commands below
document the development fixtures. They are not a production installer.
Keep private directories separate. Use an absolute path for each input.

- Set `F` to the history-enabled 0.5.1 build CLI with its matching libexec tools
  and `CLI` to the PC-15 release-mode CLI with webchat support.
- Set `RIG` to the existing Rig adapter from `spikes/rig-workers` built with
  `http-tls`. Set `model` to the qualified WASI P3 model adapter component
  matching the digest below. Use the existing loopback Ollama service with
  `gemma3:latest`. No hosted model or external credentials are required.
- Use Node 24, the locked SDK dependencies, jq, OpenSSL and the checked-in
  webchat builder. Reserve loopback ports 49419 through 49421. Changing the
  worker endpoint requires matching grants, profile configuration and new
  signed releases.

## Private development bindings

The adapter requires a tool definition for its tools protocol. The worker
requests zero tools and has no tool grants. The adapter binding exposes
none. The setup copies the installed registry into the private fixture and
sets just the permission ceilings for the two digital definitions. The
installed registry and all runtime binaries stay unchanged.

```sh
set -eu
umask 077
: "${F:?}" "${CLI:?}" "${RIG:?}" "${model:?}"
test ! -e target/manual && test ! -e target/worker && test ! -e target/rig || exit 1
(cd sdk && npm ci --no-audit --no-fund && npm run build)
test "$(shasum -a 256 "$model" | awk '{print $1}')" = 99ebf7e04b56666195a3f36e746ec55d629a2c7c1f40750f6d059b31701fe336
(mkdir -p target/rig/binding target/rig/continuations
cd target/rig
if [ ! -f binding/token ]; then openssl rand -hex 32|tr -d '\n'>binding/token; fi
jq -n --arg root "$PWD" '{schema_version:1,local_development:true,profile:{schema_version:1,name:"assistant",scope:{project:"purchase",environment:"local",application:"sale",tenant:"local"},provider:"ollama",model:"gemma3:latest",endpoint_binding:"approved",capabilities:["tools","continuations"],max_output_tokens:128,timeout_ms:45000},actor:"alex_morgan",capabilities:["tools","continuations"],secret_handles:[],endpoint_url:"http://127.0.0.1:11434",allowed_authorities:["http://127.0.0.1:11434"],listen:"127.0.0.1:49421",token_file:($root+"/binding/token"),continuation_directory:($root+"/continuations"),tool_definitions:{classify:{description:"Classify a support request",parameters:{type:"object",properties:{message:{type:"string",maxLength:256}},required:["message"],additionalProperties:false}}}}' > adapter.json
jq '{schema_version:1,actor,scope:.profile.scope,profiles:["assistant"],capability:"model",endpoint:.listen,schemas:[],tools:[]}' adapter.json >binding/config.json)
cp -R "$(dirname "$F")/../libexec/fastgentic/registry" target/rig/registry
for pair in flow:sale:willow worker:advice:analyse; do
  kind=${pair%%:*}
  part=${pair#*:}
  file=target/rig/registry/$kind.extension.json
  jq --arg key "${part#*:}" --slurpfile app "docs/prototypes/pc17/digital/${part%:*}.json" \
    '.permissions=$app[0].capabilities[$key].permissions' "$file" > "$file.new"
  mv "$file.new" "$file"
done
for mode in manual worker; do
  "$F" init "target/$mode"
  (cd "target/$mode" && "$F" build infrastructure.json -o history.wasm)
done
(cd target/worker
jq -n --arg hash "$(shasum -a 256 "$model"|awk '{print $1}')" '{composed:$hash}' > lock.json
jq -n '{identities:{},routes:{model:{capability:"model",contract:"local.model@1",max_grants:["fs:model","model:tools","model:continuations","model:profile:assistant","tcp:connect:127.0.0.1:49421"]}}}' >bindings.json
"$F" package-profile --component "$model" --lock lock.json --bindings bindings.json --signing-key .fastgentic/development.pem --key-id development --tenant local --expiry-ms 2000000000000 --output model-package)
```

## Sign, bind and render

The workspace file sets the table bindings and stage hints. The signed
review and sale releases supply the evidence and available actions. Only
the worker profile can dispatch the internal advice capability and model.
The public SDK profile excludes both. The authenticated participant is a
synthetic reviewer. Restrict the fixture to local use.

```sh
for mode in manual worker; do
  if [ "$mode" = worker ]; then
    export FASTGENTIC_REGISTRY="$PWD/target/rig/registry"
    extra=advice
    d="$PWD/docs/prototypes/pc17/digital"
  else
    unset FASTGENTIC_REGISTRY
    extra=
    d="$PWD/docs/prototypes/pc17/human"
  fi
(cd "target/$mode"
for app in review sale $extra; do "$F" build "$d/$app.json" -o "$app.wasm" >"$app-build.log" 2>&1 || { tail -c 750 "$app-build.log"; exit 1; }; done
jq -s 'add' review.routes.json sale.routes.json ${extra:+advice.routes.json} > aliases.json
for cap in $(jq -r 'keys[]' aliases.json); do jq --arg name "$cap" '.[$name]' aliases.json > "$cap.signed.json"; done
jq 'del(.analyse) | {actor:"operator",workspace_deployment:"deployment.json",public:(to_entries|map(.key as $id|.value.manifest|fromjson|{key:(.contract|split("@")[0]),value:[$id,.contract]})|from_entries)}' aliases.json > profile.json
jq --arg root "$PWD/" --slurpfile trust .fastgentic/trust.json --slurpfile policy "$(dirname "$F")/../libexec/fastgentic/resource-policy.json" --slurpfile sale "$d/sale.json" '{identities:{operator:{actor:"operator",tenant:"local",scopes:[]},alex_morgan:{actor:"alex_morgan",tenant:"local",scopes:((keys|map("invoke:"+.))+["conversation:detail"]+([$sale[0].actions[].execution_event.subscription|"deliver:"+.]|unique))},store:{actor:"store",tenant:"local",scopes:["invoke:execution-store","execution-store.manage","fs:state"]}},routes:((to_entries|map({key:.key,value:{component:($root+(.value.manifest|fromjson|.contract|split(".")[0])+".wasm"),release:($root+.key+".signed.json")}})|from_entries)+{"execution-store":{component:($root+"history.wasm"),release:($root+"history.release.json"),infrastructure:true,files:[{scope:"fs:state",path:($root+"historystate"),guest_path:"/data",read_only:false}]}}),trust_roots:$trust[0],resource_policy:$policy[0],execution_limits:{deadline_ms:60000,fuel:200000000,dispatch_depth:8},execution_store:{identity:"store",route:"execution-store",contract:"local.execution-store@1",policy_ref:"local"}}' aliases.json >deployment.json
if [ "$mode" = worker ]; then
jq --arg root "$PWD/" --arg binding "$(cd ../rig/binding; pwd)" --slurpfile src "$d/sale.json" '.identities.alex_morgan.scopes += $src[0].capabilities.willow.permissions | .routes.model={component:($root+"model-package/infrastructure.wasm"),release:($root+"model-package/model.release.json"),infrastructure:true,files:[{scope:"fs:model",path:$binding,guest_path:"/binding",read_only:true}]} | .identities.alex_morgan.scopes |= unique' deployment.json >final.json
mv final.json deployment.json
fi
mkdir -p historystate
if [ ! -f invitation ]; then openssl rand -hex 32 | tr -d '\n' >invitation; fi
{ printf 'Bearer '; cat invitation; } | shasum -a 256 | awk '{print $1}' | jq -R '{alex_morgan:.}' > principals.json
shasum -a 256 *.wasm)
node sdk/embed/build-workspace.mjs "$d/workspace.json" "target/web-$mode"
done
unset FASTGENTIC_REGISTRY
```

Start each line in a separate terminal in the checkout. Keep the adapter
running while testing the digital version. It has a one-hour idle timeout.
Stop the processes with Ctrl+C. Start on new private state after any
release change and preserve earlier profiles for rollback.

```sh
"$RIG" "$PWD/target/rig/adapter.json"
"$CLI" sdk serve target/manual --port 49420 --web-assets target/web-manual --principal-digests target/manual/principals.json --token-file target/manual-operator
"$CLI" sdk serve target/worker --port 49419 --web-assets target/web-worker --principal-digests target/worker/principals.json --token-file target/worker-operator
```

Open each printed URL. Use `pbcopy < target/manual/invitation` or
`pbcopy < target/worker/invitation` on the Mac and paste into **Invite code**.
Keep both invitations, operator tokens, adapter token, stores and signing
keys out of review bundles.

## Browser checks

Follow the [four walkthroughs](README.md) once in each mode, then repeat
each in a fresh session with the first secondary action. Verify the
outcome in the row, the reopened file and the list after navigating back.
Submit the unchecked exchange form first and verify validation prevents
progress. Then tick it and continue. Repeat for the human receipt.
The worker responds to a single closed question. The signed flow expects
the observed uppercase answer followed by LF. Any other returned text
ends in manual review. Model or transport failures require a separate
recovery path. No generated text is rendered.

Check the files, inline action and detail views at 320, 390 and 1440 pixels
in light and dark. At 390 and 1440 check the next decision and the return
to the row. At 390 also bring its controls into view. Compare two captures
per state after fonts load with animations disabled. Check horizontal
overflow and run axe WCAG 2.0 and 2.1 A and AA rules in each state.
