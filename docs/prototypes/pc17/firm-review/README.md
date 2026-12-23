# Five participants, two document analysts

Open **18 Willow Avenue** in the same webchat used for the human rehearsal.
Use the buyer and seller tabs to compare the original £635,000 memorandum
with the £625,000 proposal. Keep the agent tab open to follow the sale.

In each firm's **My matters**, choose the property. Under the case summary,
find **Your actions** and select **Review document** beside the relevant
title and revision. This starts one local model check on supported revisions.
Open originals from **Case documents** to inspect them separately. Viewing
an original leaves the review pending. After confirming, choose **Back to
case** to see the remaining work. Keep all data synthetic.

| Firm | Try this evidence | What to check |
| --- | --- | --- |
| Buyer | Mortgage offer summary, revision 1 | Does the contribution include a fee allowance? |
| Seller | Fixtures and fittings, revision 1 | Is the seller taking anything away? |
| Either | Memorandum of sale, revision 2 | What does the price clause say about acceptance? |

An ordinary review, such as the roof survey, still follows the human route.
The workers have no tools and cannot sign, release funds, approve exchange
or record a human review. The test gateway exposes neither analyst to
public calls. Each model adapter accepts a different authenticated firm.
They use the same local Ollama engine.

## What this tests

[Signed flow changes](overlay.json) select a worker from the server's
authorised review read and the exact PMD digest. The analyst permissions pin the exact worker instructions. Changing a worker
requires a reviewed plan digest in the caller, worker and firm grants.
The model sees a signed
copy of the synthetic passage. An affirmative response selects a specific
review prompt. Other completed responses request manual inspection.
Unknown document hashes keep the usual human review. A failed model call
may stop the task. Check its execution before retrying.

The [two workers](workers.json) run within their respective firm sessions
using [separate bindings](access.json). This is assisted review. Independent
delegated principals, unattended queue work, retrieval from newly submitted
files and durable reassignment on failure remain open. No approvals, signatures,
or other legal decisions have been delegated to a model.

## Reproduce locally

Start with the [private portfolio fixture](../../../../examples/house-buying/signing/delivery/README.md#reproduce-the-webchat-portfolio).
Use a host containing the [scope projection change](../../../adr/0065-principal-scope-projection.md).
Use a clean private directory `D`, the existing scoped portfolio registry
`REG` and the worker registry from the [local model setup](../qualification.md)
at `target/rig/registry`. Set `MODEL` to the qualified model adapter from that
setup. Keep its original digest. Use the same webchat assets as the human sale.
Run in the repo root.

```sh
set -eu
umask 077
SRC="$PWD/docs/prototypes/pc17/firm-review"
mkdir -p "$D"
jq -sc '.[0]*.[1]' examples/house-buying/portfolio/application.json "$SRC/overlay.json" > "$D/portfolio.json"
cp "$SRC/workers.json" "$D/workers.json"
for app in portfolio workers; do
  registry="$D/$app-reg"
  mkdir "$registry"
  cp -R "$REG/" "$registry/"
  cp target/rig/registry/worker.extension.json target/rig/registry/worker-runtime.wasm "$registry/"
  for kind in flow sor worker; do
    file="$registry/$kind.extension.json"
    jq --slurpfile app "$D/$app.json" --arg kind "fastgentic.$kind@1" \
      '.permissions=([$app[0].capabilities[]|select(.kind==$kind)|.permissions[]]|unique)' "$file" > "$file.new"
    mv "$file.new" "$file"
  done
  "$COMPILER" build "$D/$app.json" "$registry" "$D/$app-build"
done
PORTFOLIO="$D/portfolio-build/application.wasm"
node sdk/tests/house-session-fixture.cjs "$ROOT" "$PORTFOLIO" "$SIGNING" "$SQLITE" "$ATTESTATION" "$PMD" "$WEB" "$CLI" 61165 "$DELIVERY" "$RECEIVER/receiver-key" 127.0.0.1:61167 "$CLEARANCE" --firm-review "$D/workers-build/application.wasm" "$MODEL"
```

Run the native factory and the assignment check with `--portfolio` as in the
human fixture. Use the same receiver setup and five invitations. Before
starting the gateway, bind both adapters using the private local Rig
template. Do not reuse the template's credentials or continuation store.

```sh
PROJECT="$ROOT/session/workspace/project"
for side in buyer seller; do
  folder="$ROOT/$side"
  binding="$PROJECT/${side}_model"
  mkdir -p "$folder/continuations"
  jq --arg folder "$folder" --arg path "$binding/token" --slurpfile cfg "$binding/config.json" \
    '.actor=$cfg[0].actor | .listen=$cfg[0].endpoint | .token_file=$path |
     .continuation_directory=($folder+"/continuations") | .profile.scope=$cfg[0].scope' \
    target/rig/adapter.json > "$folder/adapter.json"
done
```

Run `"$RIG" "$ROOT/buyer/adapter.json"` and
`"$RIG" "$ROOT/seller/adapter.json"` in separate terminals.
Keep ports 49521 and 49522 available on loopback. Launch
`"$CLI" demo run house-buying-assisted --local-profiles "$PROFILES"` with
`ROOT="$PROFILES/house-buying-assisted"`. The factory prepares the five human
identities and invitations. Stop the gateway, receiver and both
adapters to finish. Use a fresh factory for a different operating mode.

## Browser verification

Use a separate disposable sale for tests. Set `URL` to the printed loopback
address without any invitation or handoff fragment. Run
`node sdk/tests/house-firm-review.mjs "$ROOT" "$URL" "$OUT"` after the
[entry check](../../../../sdk/tests/house-warmup.mjs). The test signs in
five participants in one Chromium profile, checks portfolio counts and
private document visibility, then requests both assessments. It checks that the AI response alone leaves the review open. For the expected findings,
it clicks the confirmation and checks the review receipt in the shared record. Inspect the reported findings and
desktop and phone captures. An inconclusive model answer tests the fallback
only. It does not establish correct classification.
