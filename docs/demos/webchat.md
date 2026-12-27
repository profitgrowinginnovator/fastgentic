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

Try **My matters** → **18 Willow Avenue** → **Your actions** as the buyer’s conveyancer. Review the mortgage summary. The AI finding leaves the task open until you record your decision. Check the action list again in the same case.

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

Keep all five tabs. Open **18 Willow Avenue** in each firm’s **My matters**.
Under the case summary, **Your actions** lists the outstanding reviews
by title and revision. Choose **Review document** beside **Mortgage offer
summary** on the buyer side or **Fixtures and fittings** on the seller side.
You can inspect the evidence in **Case documents** without starting any
work. Use **Back to case** to return to the action list.

[![Three reviews on the buyer’s case, each tied to a revision](screens/case-reviews.png)](screens/case-reviews.png)

[Buyer’s action list on a phone](screens/case-reviews-phone.png) · [Seller’s action list](screens/sale-reviews.png)

Local Gemma checks the synthetic passage.
The buyer's analyst looks for the allowance for fees. The seller's analyst
checks whether anything will be removed.

| Buyer’s firm | Seller’s firm |
| --- | --- |
| [![Buyer’s AI finding on the mortgage summary](screens/firm-buyer.png)](screens/firm-buyer.png) | [![Seller’s AI finding on the fixtures list](screens/firm-seller.png)](screens/firm-seller.png) |

Choose **Record review** after you’ve checked the finding. **Complete**
confirms the review for this revision. Choose **Back to case** and the completed review drops off the list. Signatures and exchange are separate
decisions. Try **Memorandum of sale** revision 2 with either firm, then
choose **Review document** beside **Roof survey extract** to compare a manual review.

[Run the assisted sale](#launch-a-five-role-sale)
· [Buyer’s firm on a phone](screens/firm-buyer-phone.png)
· [Seller’s firm on a phone](screens/firm-seller-phone.png)

The earlier CLI 0.5.4 walkthrough uses two analysts on demand. In the 0.5.6
package with CLI 0.5.5 the estate agent starts work once for **18 Willow Avenue**.
Both firms process their assigned excerpts, including separate checks of
the memorandum. Opening a saved finding after restart does not call the
model again. Upload **Buyer-contribution.pmd** as the buyer and **Seller-fixtures.pmd**
as the seller to trigger the two additional checks. A submission recorded while
paused is picked up on resume, including after restart. Other files need manual
review. Each firm still records its own decision.

## Sign in manually or return later

Keep the terminal open while you work. Each tab uses a separate one-time sign-in ticket. If a tab fails to open, visit the printed address in a new tab and enter the matching **Invite code**. To open tabs yourself, add `--no-open`. Keep codes out of screenshots and logs. [Resume a session](../../README.md#come-back-to-your-work) to see your previous decisions.

To change the layout, compare the [workspace JSON](../../examples/house-buying/portfolio/workspace.json) with the [shared section contract](../../sdk/embed/README.md#actions-beneath-a-summary). Changing a label never grants access to a task.
