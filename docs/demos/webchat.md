# Try a case in Fastgentic webchat

What happens after you click **Approve**? Try sending an invoice to the payment queue, then follow the same idea across five people buying and selling a home.

Install the CLI with [Cargo Binstall](../../README.md#install-fastgentic). Each @published reference resolves to the latest signed example independently of the CLI version. The document and inference providers are included on Apple Silicon macOS and x86-64 Linux.

## Invoice and onboarding desk

Run both commands in a private terminal.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/review-desk/demo.json
fastgentic demo run review-desk
```

[![Choose an invoice or customer and act from the review desk](../prototypes/pc15/screens/desk-1440-light.png)](../prototypes/pc15/screens/desk-1440-light.png)

1. Select **Northbank Print**. Compare the order and delivery evidence, then choose **Release to payment queue**. Return to the list to see the next stage. The practice desk moves no money.
2. Find **Noor Hamid** and choose **Record consent**. The case advances to identity and address checks. Try a row action without first opening the detail.
3. Stop the server and open the same durable profile again. Sign in as the same person to see the saved decisions.

| Check the invoice | Resume a saved decision |
| --- | --- |
| [![Compare quantities before releasing an invoice](../prototypes/pc15/screens/variance-detail-1440-light.png)](../prototypes/pc15/screens/variance-detail-1440-light.png) | [![Restored decision stages in the durable desk](../prototypes/pc15/history/history-restored-1440-dark.png)](../prototypes/pc15/history/history-restored-1440-dark.png) |

## Launch a five-role sale

Choose one sale. Each starts with five signed-in tabs and independent permissions. For a human review, run

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/house-buying/demo.json
fastgentic demo run house-buying
```

For local AI assistance install [Ollama](https://github.com/ollama/ollama/releases/tag/v0.40.21), then run

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/house-buying-assisted/demo.json
fastgentic demo run house-buying-assisted
```

In the assisted sale, choose **Start interactive sale** or **Start simulation** in the estate agent tab. Keep all five tabs open. The [simulation walkthrough](#try-the-same-sale-with-two-ai-analysts) explains how the separate firms and fictional clients act. The step-by-step instructions below are for the manual sale.

| Human review | Assisted review |
| --- | --- |
| [![Review the mortgage summary](screens/manual-review-phone.png)](screens/manual-review.png) | [![Check the fee allowance](screens/firm-buyer-phone.png)](screens/firm-buyer.png) |

## One property, five people

Run `fastgentic demo doctor house-buying` in a second terminal to find the installation directory. For the assisted sale, use `house-buying-assisted` instead. Open `files/samples` inside that directory for `Buyer-contribution.pmd`, `Seller-fixtures.pmd` and the reviewed documents. Use only the synthetic documents provided with this sale. Settlement and registration are simulated.

Start with [18 Willow Avenue](screens/buyer.png). Both customers see their own case. The two conveyancers and the estate agent choose an assigned sale in **My matters**. Try an earlier revision in **Case documents** and compare what each person can see.

[![Estate agent choosing a sale and viewing the documents shared with their role](screens/agent.png)](screens/agent.png)

### 1. Decide on the revised price

Scroll to **Your actions** beneath the summary. Select the requested PMD file and choose **Upload document**. Check the receipt. A submitted document stays private until separately published and shared. Each customer chooses **Review revised offer** and considers the change from £635,000 to £625,000. Accept in both workspaces to continue.

| Buyer | Seller |
| --- | --- |
| [![Buyer’s contribution request and offer review](screens/buyer-phone-dark.png)](screens/buyer-phone.png) | [![Seller’s fixtures request and offer review](screens/seller-phone.png)](screens/seller-phone.png) |

### 2. Compare the contract before signing

Return to the buyer’s conveyancer tab. **Refresh case** retrieves the next step. Choose **Review and sign**, upload the assigned revision and inspect the changes before confirming. The seller’s conveyancer sees **Review and countersign**. Expand **Revision details** to compare file fingerprints.

[![The conveyancer compares the assigned DOCX revisions before confirming](screens/docx-comparison.png)](screens/docx-comparison.png)

[Signing on a phone](screens/signature-phone.png) · [Countersigning in dark mode](screens/countersign-dark.png)

### 3. Follow the handoff to key release

Repeat the signature checks for the PMD. After the receiver acknowledges both files, the firms can answer and approve the evidence enquiry. Each customer authorises exchange. The buyer’s conveyancer records exchange, verifies simulated funds and completes the sale. The agent can then release the keys. Finish by recording simulated registration.

[![Case at simulated registration](screens/registered.png)](screens/registered.png)

## Try the same sale with two AI analysts

For the local 0.5.12 candidate use the matching 0.5.7 CLI build and open all five participants.
In the estate agent tab for **18 Willow Avenue**, choose a mode once.

- **Start interactive sale** leaves decisions with the buyer and seller.
  Follow the waiting indicator to the named tab. The buyer proposes £625,000
  and the seller accepts or declines. Confirm the gift, submit the buyer’s
  statement, then decide whether the shed stays and submit the fixtures list.
  Both clients separately authorise exchange for 12 January 2027.
- **Start simulation** uses pre-authorised fictional client instructions
  for the full sale. No further clicks are required.

Try **Take the shed**, then **Ask to keep the shed** in the buyer tab.
The seller can agree to leave it or put the transaction on hold. An agreed
exclusion requires amended evidence because the supplied confirmation says
the shed stays. A repayable loan conflicts with the buyer’s statement.
Neither case allows automatic signing of contradictory documents.

Two AI analysts check the documents and submissions. The signed workflows
and synthetic participants handle test signatures, evidence, exchange,
simulated funds, key release and registration. No real consent, funds or
registration are involved.

If a check fails, inspect the current case before taking further action.
The installed gateway coordinates the sale. Keep the participants signed in
so each step has a current session. Closing a tab can leave the next action
waiting for that participant. Rejoin the same running workspace to see
progress. After a gateway restart the records survive and the simulation
cannot start again in that session. Use a fresh session for a new demonstration.
Use **house-buying** for the manual walkthrough.

## Sign in manually or return later

Keep the terminal open while you work. Each tab uses a separate one-time sign-in ticket. If a tab fails to open, visit the printed address in a new tab and enter the matching **Invite code**. To open tabs yourself, add `--no-open`. Keep codes out of screenshots and logs. [Resume a session](../../README.md#come-back-to-your-work) to see your previous decisions.

To change the layout, compare the [workspace JSON](../../examples/house-buying/portfolio/workspace.json) with the [shared section contract](../../sdk/embed/README.md#actions-beneath-a-summary). Changing a label never grants access to a task.
