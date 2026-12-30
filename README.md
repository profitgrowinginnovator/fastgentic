# Fastgentic

**Build a business application in JSON. Ship it as signed WebAssembly. Get the JSON back whenever you need it.**

A flight gets cancelled. An assistant finds two ways home. A rule checks the fare against company policy. A manager approves the exception from their phone. The next morning, the traveller opens the same case and sees what happened, who approved it and why.

Fastgentic runs that whole process. You describe the work, the people, the data and the permissions in JSON. A Rust host runs the signed application, saves its progress and resumes it after a restart. The shared webchat turns the current state into forms, documents, decisions and conversation.

[Try a demo](#try-a-demo) · [Build your first application](#build-your-first-application) · [Explore the JSON](docs/application-blueprint.md) · [Read the architecture](ARCHITECTURE.md)

## One property, five people

A survey finds £10,000 of roof repairs at **18 Willow Avenue**. Should the buyer offer £625,000 or keep the original £635,000 price? In the interactive sale, the buyer and seller make the decisions. The estate agent and both conveyancers handle incoming requests automatically.

[![The buyer chooses between £625,000 and £635,000 while the three automated roles explain their next steps](docs/demos/screens/house-buyer-offer.png)](docs/demos/screens/house-buyer-offer.png)

| The seller decides whether the shed stays | The buyer checks the price and authorises exchange |
| --- | --- |
| [![The seller can leave the shed or put the sale on hold after a request from the buyer’s conveyancer](docs/demos/screens/house-seller-fixtures.png)](docs/demos/screens/house-seller-fixtures.png) | [![The buyer can authorise or withhold exchange after both conveyancers verify the documents](docs/demos/screens/house-buyer-exchange.png)](docs/demos/screens/house-buyer-exchange.png) |

[Try the interactive sale](#house-buying-with-ai-assisted-review) · [See simulated registration on a phone](docs/demos/screens/house-registration-mobile.png) · [Run the manual sale](#house-buying) · [Follow all five roles](docs/demos/webchat.md#one-property-five-people)

## Review invoices and onboard customers

| Example | What each reviewer sees |
| --- | --- |
| [Review desk](examples/review-desk/README.md) | Eight practice cases per person, with independent decisions and saved progress |
| [Shared inbox](examples/shared-inbox/README.md) | Two tasks shared by five people, with exclusive claims and a common history |

The review desk puts invoices and customer applications side by side. Open a row to inspect the evidence, or take the next action directly from the list. Each participant can return to their own saved decisions.

[![Fastgentic invoice and onboarding review desk with amounts, priorities and row actions](docs/prototypes/pc15/screens/desk-1440-light.png)](docs/prototypes/pc15/README.md)

| Northbank Print · Invoice review | Noor Hamid · Customer onboarding |
| --- | --- |
| [![Compare the Northbank Print invoice with the purchase order and delivery record](docs/prototypes/pc15/screens/match-detail.png)](docs/prototypes/pc15/screens/match-detail.png) | [![Review Noor Hamid’s consent evidence and available actions](docs/prototypes/pc15/screens/consent-detail-1440-light.png)](docs/prototypes/pc15/screens/consent-detail-1440-light.png) |
| Choose **Release to payment queue** to move on to scheduling. The practice case moves no money. | Choose **Record consent** to continue to identity and address checks. |

[Try the review desk](#invoice-and-onboarding) · [See a price discrepancy](docs/prototypes/pc15/screens/variance-detail-1440-light.png) · [Check company ownership](docs/prototypes/pc15/screens/ownership-detail-1440-light.png)

<details>
<summary>See the mobile experience and saved decisions</summary>

| Invoice evidence | Customer consent | After signing back in |
| --- | --- | --- |
| ![Invoice price discrepancy on a phone](docs/prototypes/pc15/screens/variance-detail-390-light.png) | ![Consent review in dark mode](docs/prototypes/pc15/screens/consent-detail-390-dark.png) | ![Restored case stages on a phone](docs/prototypes/pc15/history/history-restored-390-light.png) |

</details>

## What will you build?

| You decide | Fastgentic handles | Explore |
| --- | --- | --- |
| Which steps always happen in order? | **Flows** branch on facts, call capabilities, wait for events and resume from saved progress. | [Travel disruption](docs/tutorials/deterministic-flow.md) |
| Where can AI help? | **Agentic workers** use scoped tools and model profiles. A separate decision model can answer a bounded question for a worker or a deterministic flow. | [Rig and decision models](docs/application-blueprint.md#give-a-worker-one-job) |
| Who must approve? | **Human workers** get an inbox with deadlines, evidence, delegation, escalation and a decision history. | [Review a contract](docs/tutorials/human-task.md) |
| What can the assistant cite? | **Knowledge retrieval (RAG)** searches permitted documents and checks the cited version before disclosure. | [Policy search](docs/tutorials/knowledge-rag.md) |
| What records does the business own? | **Custom systems of record** define entities, relationships, validation rules and transactions. | [Stock and suppliers](docs/application-blueprint.md#model-your-own-records) |
| What starts the work? | **Events and timers** wake waiting flows. A signed schedule starts a flow, agentic worker, event or human task once or on a recurring calendar. | [Schedule work](docs/application-blueprint.md#start-on-a-schedule) |
| What should people see? | **JSON-render** presents the next permitted action in a shared workspace. The server checks it again at submission. | [Embed webchat](docs/sdk/release-quickstart.md) |

This table describes the source project. The three webchats below use signed demo packages. The [source guide](docs/application-blueprint.md) identifies features that require a newer build.

### Change the rule, keep the application

Suppose an outage affects eleven customers. Should the team close it automatically if the model says everything looks fine? This rule in the [incident worker](examples/workers/incident.json) marks it for human review. A [flow with a work queue](docs/application-blueprint.md#put-the-decision-in-the-right-inbox) can then assign the review.

```json
{
  "fields": {
    "outage": { "type": "boolean" },
    "affected": { "type": "integer", "min": 0, "max": 200 }
  },
  "condition": "outage && affected > 10"
}
```

Change `> 10` to `>= 10` and the tenth customer now triggers review too. Test the boundary, sign a new build and activate it for new cases. The same worker runtime also [reviews invoices](examples/invoice/application-ai.json) using completely different facts and rules.

## Install Fastgentic

Install the latest stable release with [Cargo Binstall](https://github.com/cargo-bins/cargo-binstall#installation).

```sh
cargo binstall fastgentic
fastgentic --version
```

Fastgentic supports macOS, Windows and GNU/Linux on x86-64 and ARM64.

## Try a demo

The [version 2 descriptors](docs/operations/self-describing-demos.md) require a runtime with `fastgentic demo describe`, available in the [stable CLI 0.5.4](https://github.com/profitgrowinginnovator/fastgentic/releases/tag/v0.5.4). Check `fastgentic --version` before following version 2 instructions. The `@published` selector resolves the signed version available for each demo, which can still be version 1. Each example publishes independently. House buying uses the document validator and model adapter available on Apple Silicon macOS and x86-64 Linux. Preparation checks its signed snapshot and uses your installed Fastgentic runtime.

Pick a demo and run its two commands in a private terminal. `prepare` downloads and verifies the package. `run` starts a private case and opens a signed-in browser tab for each participant. Keep the terminal open. Each tab has its own permissions, even in the same browser.

### Invoice and onboarding

Start here for a quick tour without a model download. Try the two cases [pictured above](#review-invoices-and-onboard-customers).

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/review-desk/demo.json
fastgentic demo run review-desk
```

Reloading a demo tab returns you to sign-in. Use the same participant’s invite code to continue where you left off. Each tab keeps its own sign-in in memory so you can try different roles side by side.

To [see your saved decisions](docs/prototypes/pc15/history/history-restored-1440-dark.png), stop the server and use the resume command it prints. You can also find the session ID with `fastgentic demo sessions review-desk`, then run `fastgentic demo run review-desk --resume <session-id>` and sign in as the same participant. Running without `--resume` starts a new session.

### Shared inbox

After its first signed publication, use the separate team package.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/shared-inbox/demo.json
fastgentic demo run shared-inbox
```

[Run Shared inbox from source](examples/shared-inbox/README.md#run-from-source) to start five reviewers with two synthetic tasks in Fastgentic webchat. Choose **Open & claim** on Northbank Print in one tab. Switch to another tab to see who owns the invoice, then review Noor Hamid’s address evidence. Only one reviewer can claim each task.

| Shared inbox | Claimed invoice |
| --- | --- |
| [![Invoice and onboarding tasks available to the team](docs/evidence/pc15-5/team-desktop.png)](docs/evidence/pc15-5/team-desktop.png) | [![Claimed Northbank Print invoice with evidence and decision options](docs/evidence/pc15-5/team-detail.png)](docs/evidence/pc15-5/team-detail.png) |

[See the shared inbox on mobile](docs/evidence/pc15-5/team-mobile.png)

### House buying

Negotiate the offer on **18 Willow Avenue** in the buyer and seller tabs. Open **My matters** as either conveyancer or the estate agent. Follow **Your actions** under the summary to review evidence, countersign and hand over the keys. [Walk through the sale](docs/demos/webchat.md#one-property-five-people).

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/house-buying/demo.json
fastgentic demo run house-buying
```

### House buying with AI-assisted review

For local inference, install [Ollama](https://github.com/ollama/ollama/releases/tag/v0.40.21) and select `ollama`. For hosted inference [supply the endpoint and model](docs/operations/self-describing-demos.md#configure-inference).

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/house-buying-assisted/demo.json
fastgentic demo run house-buying-assisted
```

Keep all five tabs open. In the **estate agent** tab, choose **Start interactive sale** to make the buyer’s and seller’s decisions yourself, or **Start simulation** to watch the entire sale run with fictional instructions. [Follow the assisted walkthrough](docs/demos/webchat.md#try-the-same-sale-with-two-ai-analysts).

[![Estate agent’s start screen for 18 Willow Avenue with the interactive sale and hands-free simulation options](docs/demos/screens/house-sale-start.png)](docs/demos/screens/house-sale-start.png)

### Network operations and travel preview

Restore a fibre link in Leeds or help four travellers get home after a cancelled flight. Both previews use Fastgentic webchat with simulated providers. Neither needs an API key.

| Network operations | My journey |
| --- | --- |
| [![Network incident queue](docs/demos/screens/network-home-desktop-light.png)](docs/demos/network-travel.md#network-operations) | [![Route options after cancellation](docs/demos/screens/travel-home-desktop-light.png)](docs/demos/network-travel.md#my-journey) |

[Explore the decisions, review screens and mobile layouts](docs/demos/network-travel.md).

**Availability.** Use Fastgentic 0.5.6 or later for the current Travel manager inbox. Supervised MCP support starts at 0.5.5. Older 0.5.4 packages predate this feature. Both previews use synthetic data. Reroutes and bookings are simulated.

#### Network operations

Three operator tabs open. In Leeds, check the spare capacity and choose **Reroute to edge-b**. Verify the recovery in one session and roll back in another. The third operator can escalate to the field lead. Each session has its own incident history.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/network/demo.json
fastgentic demo run network
```

#### Travel and fare approvals

Five tabs open for four passengers and a manager. In Alex’s tab, request the £385 flight. In Jordan’s **Travel approvals** inbox, refresh the requests and open Alex’s row. Approve the £135 exception, then reopen Alex’s route actions to see the simulated booking. Try declining Zoe’s request or choosing the £145 train for Mina.

| Review the queue | Compare the fare and decide |
| --- | --- |
| [![Jordan’s approval queue](docs/demos/screens/travel-queue-desktop-light.png)](docs/demos/screens/travel-queue-desktop-light.png) | [![Fare, policy limit and alternative](docs/demos/screens/travel-decision-desktop-light.png)](docs/demos/screens/travel-decision-desktop-light.png) |

[See the phone layout](docs/demos/screens/travel-decision-mobile-dark.png) · [Follow the handoff step by step](docs/demos/network-travel.md#ask-for-a-fare-exception)

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/travel/demo.json
fastgentic demo run travel
```

### Signing in

If a browser tab fails to open, use the printed local address and enter that participant’s **Invite code**. Add `--no-open` to launch manually. Keep codes private. Redirected output, `--json` and `--quiet` suppress codes and automatic sign-in.

### Come back to your work

Press Ctrl-C to stop the services. To reopen the same case, use the session ID shown by the first command.

```sh
fastgentic demo sessions house-buying
fastgentic demo run house-buying --resume SESSION_ID
```

Replace `house-buying` with any demo name. A fresh run creates a separate case. A resumed case keeps its original runtime and application. Practice credentials expire after 58 minutes and 20 seconds for a sale and four hours for the desk. Start a fresh session after expiry. [Versions, credentials and storage](docs/demos/README.md)

## Build your first application

Start with a small flow you can inspect end to end. The generated application takes a message and returns it. Open `application.json` to see the input, the rule that rejects empty messages and the output mapping.

<!-- hello-start -->

```sh
fastgentic init hello
cd hello
fastgentic validate application.json
fastgentic build application.json -o application.wasm
fastgentic build infrastructure.json -o infrastructure.wasm
fastgentic test application.json
fastgentic run application.wasm --profile local
```

In a second terminal, change into the same hello directory and run these commands.

```sh
fastgentic invoke hello.echo --input input.json
fastgentic inspect application.wasm
fastgentic export application.wasm -o exported.json
```

The completed execution contains the output `{"message":"hello"}` in its `output_json` field. Stop the service with Ctrl-C. The project retains its execution history under `.fastgentic/state`.
<!-- hello-end -->

### Make a change and take it with you

Open `exported.json`. Fastgentic recovered the canonical application definition from the verified component. Formatting and file includes may differ from the original. The definition excludes your private key, credentials, database contents and execution history.

First rebuild the export unchanged. Then try changing the branch’s `equals` value from `""` to `"blocked"`. The revised flow rejects that word instead of an empty message. Keep the same field names so the exported input and output schemas still match. Use a new output filename for each revision.

```sh
fastgentic validate exported.json
fastgentic build exported.json -o revised.wasm
fastgentic inspect revised.wasm
fastgentic export revised.wasm -o revised.json
```

Keep the release and route files beside each WASM artifact. Existing executions keep their version. A compatible update can change the business rules without rebuilding the host or webchat.

Then adapt an [example](examples/README.md), [embed a signed application in your app](docs/sdk/release-quickstart.md), or [add an extension](docs/extensions.md). Contributors can use the [source website setup](docs/demos/source-development.md) and [contributing guide](CONTRIBUTING.md).

[CLI reference](docs/cli.md) · [Getting started](docs/getting-started.md) · [Troubleshooting](docs/troubleshooting.md) · [Architecture](ARCHITECTURE.md).

## Take it further

- [Build a composed application](docs/tutorials/composed-application.md) and [configure model profiles and secrets](docs/configuration-and-secrets.md).
- [Understand signing and permissions](SECURITY.md), [choose infrastructure](docs/infrastructure.md) and [plan a private Cloud Run deployment](docs/deploy/gcp-cloud-run.md). Cloud resources may incur charges.
- [Contribute to Fastgentic](CONTRIBUTING.md) or explore the [project vision](VISION.md).

## Licence

Fastgentic is available under the [MIT License](LICENSE). Third-party notices accompany each release.
