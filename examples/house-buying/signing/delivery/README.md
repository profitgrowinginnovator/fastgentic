# Independent approval delivery

The signed receipt_delivery application reads a pair of detached approvals
from the coordinator. The countersignature commits the pair to the outbox.
The pending_delivery view filters it by current assignment, matter access,
revision, expiry, holds and terminal events. A delegate may request the
pair and submit an acknowledgement. Only the private verifier has access
to the receiver enrolment. A matching acknowledgement from that receiver
and an unchanged eligible pair are both required to insert delivery_receipt.
Delivery transports the proofs and their document fingerprints. It does
not transfer document contents or authorise exchange.

## Local qualification

Use only private synthetic directories. Build the portfolio, document_signing,
receipt_delivery and sale_clearance JSON applications with their scoped provider registries.
Supply the resulting WASI P3 components, the pinned PMD binary, the built
native CLI and host, the compiler and the P3 protocol guest directory.
Use absolute paths and unused loopback ports. Run from the repository root
with Node 24 and the SDK dependencies and Chromium installed.

```sh
node sdk/embed/build-workspace.mjs sdk/tests/fixtures/house-review/workspace.json "$WEB"
mkdir -p -m 700 "$RECEIVER_ROOT/session/workspace"
RECEIVER="$RECEIVER_ROOT/session/workspace/receiver"
node sdk/tests/house-receiver-fixture.cjs --enrol "$RECEIVER"
node sdk/tests/house-session-fixture.cjs "$ROOT" "$PORTFOLIO" "$SIGNING" "$SQLITE" "$ATTESTATION" "$PMD" "$WEB" "$CLI" 61165 "$DELIVERY" "$RECEIVER/receiver-key" 127.0.0.1:61167 "$CLEARANCE"
"$CLI" demo-service "$ROOT/factory.json"
```

Stop the factory after factory.ready appears. Inspect the preinstalled
assignments and the pending price using the read-only check. The
qualification assets have a 3,500 second deadline from preparation.
Expired synthetic assets require a new fixture and a separate session.
Start the HTTP service and keep it running during the browser test.

```sh
node sdk/tests/house-offer-gates.mjs "$ROOT"
node sdk/tests/house-session-assignments.mjs "$ROOT"
"$CLI" demo-service "$ROOT/browser.json" &
gateway=$!
printf '%s\n' "$gateway" > "$ROOT/browser.pid"
wait "$gateway"
```

Use separate absolute paths for ROOT and RECEIVER_ROOT. In a second terminal, allow for the cold P3 startup. Set AXE_SCRIPT to
the local axe-core script and CHROMIUM_PATH to the Chromium executable.

```sh
node --input-type=module -e 'import {checkEntry} from "./sdk/tests/house-warmup.mjs";import {readFileSync as read} from "node:fs";const get=p=>read(process.argv[1]+"/"+p,"utf8").trim();await checkEntry(get("url"),get("session/workspace/invitations/buyer_conveyancer"))' "$ROOT"
PROJECT="$ROOT/session/workspace/project"
node sdk/tests/house-receiver-fixture.cjs "$PROJECT/public-signers.json" "$RECEIVER" "$CLI" "$COMPILER" "$GUESTS" 127.0.0.1:61167 --supervised "$PROJECT/transport-public.json"
"$CLI" demo-service "$RECEIVER_ROOT/launch.json" &
receiver_pid=$!
node sdk/tests/house-delivery-access.mjs "$ROOT"
node sdk/tests/house-offer-restart.mjs "$ROOT" "$OUT" open
```

For a continuous browser run use the buyer phase instead of open, skip
the gateway restart and recover phase, then run seller. Omit the stopped
offer-boundary checks for that variant.

For the restart variant, stop the gateway with the buyer decision waiting. Record its actual PID
in ROOT/browser.pid on each start. Check the stopped journal with
`node sdk/tests/house-offer-boundary.mjs "$ROOT" waiting`.
Restart the same native browser service and repeat the authorised warmup.
Keep the original session, factory outputs and pending-price.json.

```sh
node sdk/tests/house-offer-restart.mjs "$ROOT" "$OUT" recover
node sdk/tests/house-offer-restart.mjs "$ROOT" "$OUT" seller
TEST_JOURNAL_DISCONNECT=1 node sdk/tests/house-signing.mjs "$ROOT" "$OUT" factory "$RECEIVER"
```

The endpoint opts the synthetic assignments into automatic dispatch.
The native factory creates a separate transport identity. The receiver
gets the public key and token digest only. The protocol-receiver service loads the signed adapter once. Wait for
receiver.ready in the receiver session before countersigning. The browser
observer never starts a host process or sends a message. The signed
workflow sends the pair. The observer compares the inbox, both proofs, signed acknowledgement
and pending set after confirmation. It must never run against real data.

### Separate lost-response test

For a separate fresh session replace the endpoint with an empty string before the clearance component argument to
house-session-fixture.cjs and omit both --supervised and the transport-public.json argument to
house-receiver-fixture.cjs. The task then has no automatic dispatch
authorisation. Skip the receiver service startup in this mode. Complete the same buyer restart and seller decision first.
Run the browser without the receiver arguments and
initiate a delegated transfer against the same live store.

```sh
node sdk/tests/house-signing.mjs "$ROOT" "$OUT" factory
node sdk/tests/house-receive.mjs "$ROOT" "$RECEIVER" "$HOST"
```

The test client starts a new independent receiver host per A2A request.
It discards the first response, checks the durable inbox and pending
sender pair, and retries the identical request. A changed message ID
must fail. Only the recovered acknowledgement goes to the signed sender.
This is a controlled test of the acknowledgement gap. Production delivery
still needs verified inter-firm enrolment, automatic dispatch and reconciliation for
unknown outcomes. Never auto-retry an unknown external effect.

For a separate client-disconnect check, leave the gateway running after
the browser test, with no other traffic, and run
`node sdk/tests/house-disconnect.mjs "$ROOT"`. It aborts a read when
the execution journal lock appears and checks a subsequent authorised
entry. It never submits a decision. For a known interrupted browser
test, inspect the journal and business receipts before resuming. With
the same session and audit directory, the browser test's resume mode
checks committed signatures and skips imported bytes. Use it only for
reconciled synthetic state. It cannot determine an unknown effect's
outcome.

For a journal disconnect regression run, set TEST_JOURNAL_DISCONNECT=1
on the browser command. A second authorised observer opens the execution
stream while each signing task is waiting. After the first page it uses
a filesystem notification to disconnect during a journal access. The
observer must reconnect to the same execution before the browser submits
the decision. The observer never writes a record or touches a lock.

## Continue the sale after automatic delivery

Build clearance/application.json with the flow and record extensions
limited to the permissions declared by those capabilities. Set CLEARANCE
to its application.wasm before preparing the session. The fixture loads
the settlement and clearance schemas, then prepares the plan, instructions and assignments in the seed before
factory materialisation. No post-install business database writes are required.

After the automatic browser run succeeds on both formats, keep the same
gateway and role invitations. Run the following from the repository root.
Set AXE_SCRIPT to a local axe-core script for accessibility checks.

```sh
node sdk/tests/house-delivery-access.mjs "$ROOT"
node sdk/tests/house-clearance.mjs "$ROOT" "$OUT"
```

After both proofs have been delivered, stop the receiver with Ctrl-C or
SIGINT to the recorded receiver PID. Stop the gateway before running
the independent read-only audit. Recreate neither store on resume.
For direct demo-service tests remove the stale readiness marker only after
confirming the old worker has exited. The native demo supervisor clears
service readiness markers on restart.

```sh
node sdk/tests/house-offer-boundary.mjs "$ROOT" completed
node sdk/tests/house-sale-audit.mjs "$ROOT" "$RECEIVER"
```

Never restart a partially completed clearance sequence without reconciling
the decision history. The browser test expects a fresh pair of deliveries.

## Reproduce the webchat portfolio

The default fixture above keeps the original 30-sale qualification seed. For the [illustrated walkthrough](../../../../docs/demos/webchat.md), use a **fresh** private factory and receiver. Keep the same build, PMD digest pin, validation and asset requirements. Substitute this command for the fixture invocation in Local qualification.

```sh
node sdk/tests/house-session-fixture.cjs "$ROOT" "$PORTFOLIO" "$SIGNING" "$SQLITE" "$ATTESTATION" "$PMD" "$WEB" "$CLI" 61165 "$DELIVERY" "$RECEIVER/receiver-key" 127.0.0.1:61167 "$CLEARANCE" --portfolio
```

Start the factory and stop it after readiness as above. In this variant the data comes from [portfolio.json](../../../../sdk/tests/fixtures/house-review/portfolio.json). The synthetic fixture renders the supplied Markdown into PMD, PDF and page assets and populates a new test database only. Real access still requires the signed routes, assignments and document grants. Verify this seed with the following command.

```sh
node sdk/tests/house-session-assignments.mjs "$ROOT" --portfolio
```

For a manual browser exercise, use the receiver setup above, including its transport binding. Use the interactive launcher below **instead of** the browser service and automated price decisions. Run once in a private terminal. It selects exactly the five human identities for the launcher. The separate delivery principal stays out of the invitation list.

```sh
set -eu
umask 077
PROJECT="$ROOT/session/workspace/project"
test ! -e "$PROJECT/principals.json"
mkdir -m 700 "$PROJECT/invitations"
jq 'del(.delegate)' "$PROJECT/principal-digests.json" > "$PROJECT/principals.json"
for role in buyer seller buyer_conveyancer seller_conveyancer estate_agent; do
  install -m 600 "$ROOT/session/workspace/invitations/$role" "$PROJECT/invitations/$role"
done
chmod 700 "$PROJECT"
"$CLI" demo run "$PROJECT" --local-webchat "$WEB"
```

Use `$ROOT/samples/Buyer-contribution.pmd` and `$ROOT/samples/Seller-fixtures.pmd` for the customer submissions. The exact reviewed revisions are [reviewed.docx](../../buyerlegal/documents/reviewed.docx) and [reviewed.pmd](../documents/reviewed.pmd). Do not upload real documents. After completing the steps and stopping the services, use `node sdk/tests/house-sale-audit.mjs "$ROOT" "$RECEIVER" --portfolio`. This checks the four completion events on the active sale separately from the historical records.

For a disposable recovery test with the browser service running at the address in `$ROOT/url`, use `node sdk/tests/house-upload-recovery.mjs "$ROOT"`. It consumes the buyer’s request, deliberately loses the response and verifies a fresh read without a second write. Start another private fixture before repeating the manual exercise.
