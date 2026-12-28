# Demo availability

[Start a signed webchat](getting-started.md) on Apple Silicon macOS with a compatible installed release. The [version 2 candidate](../operations/self-describing-demos.md) requires a runtime with `demo describe` and a signed package. Check [GitHub Releases](https://github.com/profitgrowinginnovator/fastgentic/releases) for publication. See the [browser walkthrough](webchat.md) for the case actions.

| Demo | Who signs in | What to try |
| --- | --- | --- |
| `review-desk` | Two reviewers | Release an invoice to payment scheduling and record customer consent. |
| `shared-inbox` | Five reviewers | Claim an invoice or an onboarding review. |
| `house-buying` | Buyer, seller, both conveyancers and estate agent | Review the same sale with different document permissions. |
| `house-buying-assisted` | The same five people | Start the assisted sale. The buyer and seller respond while the estate agent and conveyancers handle routine work. |
| `network` | Three participants | Review private offers and reconnect to a decision. |
| `travel` | Travellers and managers | Approve or decline a fare exception as an independent reviewer. |

All six packages use the shared Fastgentic CLI and JSON-render webchat.
See the [Network and Travel walkthrough](network-travel.md).

## Source inventory and historical qualification notes

The table tracks the development of each source variant. Pending checks refer to individual milestones. For the published snapshot use the [installation guide](getting-started.md).

| Demo or variant | Existing experience | Packaging status / concrete work |
|---|---|---|
| House Buying signed workspace | Shared webchat for case progress, assigned matters, DOCX and PMD review, revised prices, private funding review and simulated settlement | Historical source qualification. The native factory was tested with five human roles and a separate delivery delegate. Opted-in countersignatures delivered signed proofs to a separate local receiver. The new browser session recovered four interrupted streams and continued from real DOCX and PMD receipts to simulated registration. It uses synthetic settlement terms and a prepared test profile. The revised offer survived gateway restart and both parties accepted it in the same sale. A follow-up run passed DOCX and PMD delivery using the independent native protocol receiver without assisted recovery. Funding and research were tested separately. Full migration remains in [PC-17](../../prs/PRs/PC-17-house-buying.md). |
| House Buying legacy recovery and qualification | Existing portal sessions, shared Explorer worker and compatibility tests | New manual source sessions retired. Preserve signed installations for resume. The installed package still participates in release isolation checks. See [RD-14](../../prs/archived/PR-RD-14.md). |
| Travel Operations Centre | Existing browser case creation, alternatives, traveller/manager/specialist decisions, durable execution and supplier ledger | `examples/travel/demo.json` added. Ordinary Rust centre/suppliers and native dynamic session/model provisioning implemented. Browser flight selection, traveller denial, manager approval, SQLite booking and retained task/case/revision after centre restart passed. Public prepare/run and update/resume matrix remain pending. Source mode uses deterministic local ranking and real embedding retrieval; suppliers are simulated. |
| Travel approval console | CLI human approval and independently scoped identities | CLI-only source workflow; no separate website. Shares real travel WASM. Requires an ordinary signed action adapter and explicit human role/input handling before packaging; generic JSON actions now exist. |
| Basic travel disruption | CLI records and choices | CLI-only. Requires an ordinary action adapter; do not advertise a separate website. |
| Embedded React Network Desk | React assistant, topology workspace, onboarding and durable owner-scoped history through native SDK server | `examples/network/demo.json`, build-time package recipe and generic native SDK service implemented. Publication and public prepare/run browser qualification still pending. |
| Network incident / MCP variant | CLI incident flow, policy retrieval and supplier/calendar integration | Existing React desk covers topology/lookup, not every incident/MCP scenario. Full incident packaging needs model, policy-index and simulated calendar service provisioning. |
| Invoice validation | Review invoices and customer onboarding in the [review desk](../../examples/review-desk/README.md) or [shared inbox](../../examples/shared-inbox/README.md). | The standalone boolean page is retired. [SDK compatibility tests](../../sdk/tests/signed-validator.mjs) still exercise both signed outcomes. |
| Invoice-AI | CLI records, real model assessment, RAG and durable review | No separate complete invoice-AI approval website. Requires an ordinary action adapter, model/index provisioning and explicit human-review protocol. The boolean page and read-only explorer do not provide those capabilities. |
| House Buying legal review components | Signed DOCX review and audit components, source console and portal variants | Portal is included in PR-20. Do not publish separate weaker variants as the full conveyancing journey. |
| Buyer funding, seller firm, estate portfolio and cited advice | Existing portal workspaces with role-scoped views | Same session factory and cross-firm carrier as the full showcase. They are not independent prepared demos yet. |
| Generic execution explorer | Read-only React frontend, invoice and network inspection/scenario consumers | `examples/explorer/demo.json` and publisher recipe added. Independent native factory/standalone worker, real signed invoice validation and delegated network lookup, bearer denial and existing React UI passed locally. Fresh observer identities replace source credentials. Also included in conveyancing. Public preparation remains pending. |
| Contract-review catalogue iframe | Authenticated case-client component in `examples/house-buying/workspace`; requires host-supplied caller view and action bridge | Included in conveyancing UI components. No independently served backend/site; do not invent anonymous standalone authority. |
| Federation MCP Apps catalogue | `catalogue-app.jsx` requires an MCP Apps parent transport and caller-scoped tool result | Signed catalogue assets are built into federation components. Requires a compatible MCP client; not a standalone loopback website. |
| Embedded React Native / mobile starter | Native app and mobile harness | Not a local website demo. Requires platform SDK/device qualification. No claim that the website launcher replaces those requirements. |
| Hello / toy / infrastructure fixtures | Native CLI and executable WASM fixtures | Existing CLI demos and core integration tests. No invented frontend or prepared manifest. |

No new platform is qualified by the addendum yet. Apple Silicon macOS is the first build/qualification target; Linux, Windows and Intel macOS are not claimed for the complete prepared websites. The existing PR-20 source qualification remains in [PR-20 evidence](../evidence/PR-20.md).
