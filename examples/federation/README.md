# Send a countersigned enquiry to another firm

Use a completed [buyer-legal browser review](../house-buying/portal/README.md). The buyer and independent reviewer must have approved at least one enquiry. Keep the original review execution ID. The sender checks the buyer's local execution record before contacting the seller.

These commands exercise a source protocol client. For [version 2 application delivery](../../docs/operations/self-describing-demos.md), each firm prepares its own signed release and provisions its own scoped peer credentials. Never copy a peer credential into a public descriptor or a browser bundle.

From the repository root, prepare a fresh local seller workspace using the qualified example development toolchain.

```sh
npm ci --ignore-scripts --prefix examples/federation
node examples/build.mjs travel
node examples/build.mjs parallel
node examples/build.mjs federation
node examples/house-buying/portal/seller-prepare.mjs willow-seller --federated-inbox
node examples/house-buying/portal/build.mjs willow-seller/web
```

The setup creates a private, one-hour development profile. Provision the generated `willow-seller/buyer-peer.json` to the buyer worker as a private file. It authorises enquiries for one fictional case. The sender only needs its own review workspace and this file.

Start the seller in one terminal. For a single approved question use two requests, one for discovery and one for the message. For two approved questions use three.

```sh
node examples/federation/receive-enquiries.mjs willow-seller 2
```

In the buyer terminal, substitute the actual execution ID and private connection path.

```sh
node examples/federation/buyer-enquiry.mjs willow-legal/buyerlegal REVIEW_EXECUTION BUYER_PEER_FILE
```

After the listener exits, exercise the seller and conveyancer roles in Chromium. The seller uploads the synthetic certificate and the conveyancer inspects it before authorising revision 3. The test writes a screenshot under `willow-seller/screenshots`.

```sh
node examples/house-buying/portal/seller-browser-check.mjs willow-seller --authorise-only
```

These commands qualify local loopback delivery and the seller's human review. The bounded listener releases the private execution store before the browser gateway opens it.

The buyer also has a separate, read-only MCP credential. To check what a text-only client can see, run the pending check after delivering the question and before opening the browser. Run the authorised check after the browser test exits.

```sh
node examples/federation/response-reader-check.mjs willow-seller pending
node examples/federation/response-reader-check.mjs willow-seller authorised
```

## Send a revised price to the estate agent

Use a completed buyer-funding proposal that is still proposed. The estate profile only records proposed prices on this route. It checks the next revision and stores a receipt keyed by the message ID.

```sh
node examples/house-buying/portal/portfolio-prepare.mjs willow-estate --federated-inbox
node examples/house-buying/portal/build.mjs willow-estate/web
node examples/federation/receive-enquiries.mjs willow-estate 2 estatefirm
```

In the buyer terminal, use the private connection file provisioned from `willow-estate/buyer-peer.json`. Substitute the path to the signed buyer-funding deployment and its completed proposal execution ID.

```sh
node examples/federation/buyer-price.mjs BUYER_FUNDING_WORKSPACE PROPOSAL_EXECUTION PRIVATE_ESTATE_CONNECTION
```

After the listener exits, the estate agent can circulate the terms from a signed-in browser. The offer stays proposed while the two client decisions are outstanding.

```sh
node examples/federation/estate-circulation-check.mjs willow-estate
```

## Review the seller's evidence and return the decision

Start with an existing countersigned PR-18 buyer review. Prepare two fresh portal directories with separate keys, stores and peer grants. Build the audited workforce, travel and conveyancing example assets before the federation assets.

```sh
node examples/build.mjs federation
node examples/house-buying/portal/legal-prepare.mjs willow-buyer-review --federated-review
node examples/house-buying/portal/build.mjs willow-buyer-review/web
node examples/house-buying/portal/seller-prepare.mjs willow-seller-review --federated-inbox
node examples/house-buying/portal/build.mjs willow-seller-review/web
node examples/federation/enquiry-roundtrip-check.mjs willow-legal/buyerlegal REVIEW_EXECUTION willow-buyer-review willow-seller-review reopen
```

Replace `REVIEW_EXECUTION` with the execution ID from the original buyer review. The driver starts the local listeners, uses separate signed-in browser contexts for the human decisions and compares the two firms' durable receipts. Choose `accept` for a closed enquiry or `reopen` to send it back to the seller. Use fresh portal directories for each independent run.

## Run the independent invoice and network checks

The invoice check uses the official MCP Apps host bridge and a Playwright Chromium installation. With the SDK dependencies and federation dependencies installed, run these from the checkout root.

```sh
node examples/build.mjs mcp-server
node examples/invoice/serve-mcp.mjs invoice-bridge
node examples/federation/invoice-apps-check.mjs invoice-bridge
```

Set `PLAYWRIGHT_CHANNEL=chrome` to use an installed Google Chrome. For the signed network and field-technician workflow, run the network incident instructions in the [examples guide](../README.md).

### Track a delegated seller enquiry

Use the buyer legal workspace and its completed countersigned review from the conveyancing example. Select a review that requested the extension certificate. Prepare a fresh private seller directory for each journey. Run the following from the repository root with the federation assets built.

```sh
node examples/house-buying/portal/seller-prepare.mjs "$SELLER_PORTAL" --federated-inbox
node examples/house-buying/portal/build.mjs "$SELLER_PORTAL/web"
node examples/federation/seller-task-check.mjs "$BUYER_LEGAL" "$REVIEW_EXECUTION" "$SELLER_PORTAL" complete
```

Use `cancel` in place of `complete` on a second fresh directory to exercise cancellation after the seller has recorded the question. Both checks start a new signed listener for each SDK request on loopback port 49544. The status credential can observe the original peer task. The control credential can cancel that peer’s delegated child. The seller can reconcile a waiting task after queuing its authorised response with `node examples/federation/recover-seller-task.mjs "$SELLER_PORTAL/sellerfirm" "$TASK_ID"`.

To exercise the estate decision receiver, run `node examples/federation/estate-consent-wire.mjs "$ESTATE_PORTAL"` after the estate circulation browser check on a fresh federation profile. This test sends synthetic decisions from two scoped test peers. Run `node examples/federation/estate-consent-check.mjs` for the isolated decline, stale revision and replay checks.

### Share a buyer and seller price instruction

Start with a fresh federated estate portfolio in which the agent has circulated the buyer firm's £615,000 proposal using the estate browser check above. Build the audited workforce and federation assets. Prepare each client in its own private workspace and build the portal assets there.

```sh
node examples/house-buying/portal/funding-prepare.mjs willow-price-buyer --federated-inbox
node examples/house-buying/portal/seller-prepare.mjs willow-price-seller --federated-inbox
node examples/house-buying/portal/build.mjs willow-price-buyer/web
node examples/house-buying/portal/build.mjs willow-price-seller/web
node examples/federation/human-price-check.mjs "$ESTATE_PORTAL" willow-price-buyer willow-price-seller
```

The estate agent sends the circulated terms to each firm's signed inbox. The buyer and seller each use their own credential to read the exact terms and choose whether to share their decision. The sender requires the original firm's completed human instruction and compares it with the current case record before delivery. The estate firm records agreement after receiving both acceptances.

### Negotiate the completion day

After the human price check, keep the same three workspaces and run the date journey.

```sh
node examples/federation/human-date-check.mjs "$ESTATE_PORTAL" willow-price-buyer willow-price-seller
```

The buyer shares case day 30, the seller shares day 32, and the estate firm waits. The buyer then amends their proposal to day 32. Both instructions apply to the same accepted price revision. Each firm retains its own signed execution. The estate projection identifies the two matching receipts. The coordinator still checks legal authority, availability and settlement before exchange.

### Try a personal assistant

Prepare a fresh buyer workspace and run the signed gift-review form in the official MCP Apps host. Then use a buyer session to grant, revoke and renew consent before submitting the document and recovering the workforce review.

```sh
node examples/house-buying/portal/funding-prepare.mjs willow-gift --federated-inbox
node examples/house-buying/portal/build.mjs willow-gift/web
node examples/federation/invoice-apps-check.mjs willow-gift gift
node examples/federation/gift-assistant-check.mjs willow-gift --after-review-request
```

To try the seller assistant, use the three-firm setup immediately after the human price check, before sharing any dates.

```sh
node examples/federation/seller-assistant-check.mjs willow-price-seller "$ESTATE_PORTAL"
```

### Run the three-firm price and date demo in one command

With the signed assets built and a current buyer proposal from the conveyancing funding journey, the launcher provisions three new private deployments, builds their portals and drives the authenticated browser and A2A journeys. Use a directory that does not yet exist.

```sh
node examples/federation/three-firm-check.mjs BUYER_FUNDING_WORKSPACE PROPOSAL_EXECUTION willow-three-firms
```

The terminal shows the proposal, circulation, price decisions and date receipts. Screenshots stay inside the generated private workspaces. Use the same Chromium installation as the individual browser checks.

To qualify coordinator intake for the same buyer proposal, provision a fresh private coordinator. The buyer workspace must be writable for the local signing key. A previously provisioned buyer retains its key.

```sh
node examples/federation/coordinator-intake-check.mjs BUYER_FUNDING_WORKSPACE PROPOSAL_EXECUTION willow-coordination
node examples/federation/deliver-linked-proposal.mjs BUYER_FUNDING_WORKSPACE willow-coordination/coordinator PROPOSAL_EXECUTION
```

The replay returns the original receipt, including the originating buyer execution.

### Acknowledge exchange and completion

Use a newly prepared visitor transaction and a federated estate portfolio which has accepted that transaction’s original buyer proposal and matched both completion-day instructions. The coordinator intake execution is the receipt for `record_buyer_offer`. The exchange and completion IDs come from the same coordinator. On a portfolio with no milestone receipts, run the ordered-delivery qualification.

```sh
node examples/federation/milestone-delivery-check.mjs willow-visitor/sale/coordinator INTAKE_EXECUTION EXCHANGE_EXECUTION COMPLETION_EXECUTION "$ESTATE_PORTAL"
```

The check opens replacement A2A listeners, attempts completion out of order, and sends both milestones twice. The estate projection retains its own receipts. The private legal and settlement dossiers stay with the coordinator.

### Compare prices and request a date in an independent MCP Apps host

Build the React SDK before building the federation assets. After the two client price instructions and before sharing dates, open the buyer and seller applications through their scoped MCP sessions.

```sh
npm ci --prefix sdk
npm run build --prefix sdk
node examples/build.mjs federation
node examples/federation/catalogue-apps-check.mjs BUYER_PORTAL price
node examples/federation/catalogue-apps-check.mjs SELLER_PORTAL date
```

Each check launches Chromium and saves a screenshot inside its workspace. The seller sees the assistant's suggestion for human review. Only the seller's own authenticated decision can share it with the estate firm.

### Render a shared catalogue tree in MCP Apps

An authorized tool can publish a read-only presentation using the
`fastgentic.signed-presentation@1` catalogue profile. In the signed
infrastructure definition, use `catalogue_view: { profile, integrity, style_integrity }` with the
profile identifier and the `integrity` and `styleIntegrity` values returned by
`compileCatalogue`. The tool output schema should describe a
`presentation` containing the shared catalogue `spec` and optional
`patches`. The app frame takes them from the authorized tool result's
`structuredContent` after the MCP Apps handshake. Hosts without the UI
extension receive the tool's structured and text output through MCP.

This profile renders through the same bounded tree validator and catalogue
as the webchat. It has no action bridge and cannot fetch documents or
additional record pages. Work requiring those affordances stays in the
authorized workspace. The older price and date resources retain their
existing wire contracts.

Build the SDK and run `node examples/federation/catalogue-tree-check.mjs`
to exercise the bundled renderer with two synthetic nested presentations
inside a sandboxed Chromium frame. The fixture checks rendering and invalid
tree handling. Live protocol calls are covered separately.

### Verify readiness before legal exchange

A federated visitor has a separate Ed25519 receipt key at each receiving firm. The two lawyers see the audience, offer revision and agreed day before signing. Each signs a coordinator authority and a separately addressed notice for the other firm. The notice contains an opaque commitment. Only public receipt keys are paired with the coordinator during preparation.

With the conveyancing, advisory and federation example assets built and the local demo models installed, run the qualification from the checkout. Use a new private directory. The second argument to the check is the directory containing the installed public CLI.

```sh
node examples/house-buying/portal/workbench.mjs prepare willow-federated --federated
node examples/federation/visitor-check.mjs willow-federated "$(dirname "$(command -v fastgentic)")"
```

Both recipients verify the notice inside their signed WASI P3 infrastructure. Each checks its own accepted offer and most recent client date before acknowledging. Until the short acknowledgement expires, the recipient holds those terms. Exchange requires both current acknowledgements on the same coordinator transaction. Once exchange has been recorded, subsequent milestone delivery can recover from the durable exchange record.

For the focused coordinator expiry and renewal check, run `node examples/federation/readiness-lease-check.mjs`. All receipts and keys generated by the visitor stay under its private directory.


## Read or cancel a durable task from MCP

A signed infrastructure profile can expose an existing delegated task through
ordinary MCP tools. Declare the tool in `bindings.mcp.tools` with an empty
`bound_input`, a closed object input schema requiring a bounded string
`task_id`, and the following optional binding. Choose the tool name and
description for the deployment.

```json
{
  "task_control": {
    "operation": "read",
    "target": "incident",
    "contract": "service.incident@1",
    "parent_route": "a2a"
  }
}
```

The signed profile fixes the target, contract and parent route. The caller
supplies only the existing task ID. Read returns `task_id`, `status` and the
committed structured `output` when available. A new session can query the
same task ID. Use a separate signed tool with `operation: "cancel"` and the
narrow task-control grant to cancel the same task. Grant the actor
`invoke:<tool>` and `delegate:<target>`. Read workers also require
`fs:history` and `execution:observe-own`. Cancellation workers require
`fs:task-control`, `cancel:<target>` and `control-children:<parent_route>`.
Configure the scoped provider mount as in the signed handoff check.

The profile uses the `protocol-adapters` build and the SQLite guest with
`execution-history`. This profile exposes child task control through ordinary
MCP tool calls. A2A submits the delegated task and the authenticated SDK
gateway handles signed presentation actions. To qualify this route, run
`node examples/federation/signed-handoff-task-check.mjs APPLICATION LOCAL SQLITE`
with the signed catalogue fixture and the composed provider inputs.
