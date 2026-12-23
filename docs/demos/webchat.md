# Try a case in Fastgentic webchat

What happens after you click **Approve**? Try sending an invoice to the payment queue, then follow the same idea across five people buying and selling a home.

| What you want to try | Where to start |
| --- | --- |
| Launch a website with the installed CLI | [Five published demos and their commands](../../README.md#try-a-demo) |
| Review invoices and onboard customers from a source checkout | [Build a practice desk](../prototypes/pc15/durable.md#reproduce-the-local-exercise) |
| Claim a shared task with two people | [Prepare the team inbox](../prototypes/pc15/team.md#try-it) |
| Exercise the five-party handoff | [Set up the signed test environment](../../examples/house-buying/signing/delivery/README.md#reproduce-the-webchat-portfolio) |

## Invoice and onboarding desk

Use a private terminal in the repository root. After preparing the [durable profile](../prototypes/pc15/durable.md#reproduce-the-local-exercise) through its web build, run the following command instead of starting a separate SDK server.

```sh
target/release/fastgentic demo run target/durable --local-webchat target/web-durable
```

[![Choose an invoice or customer and act from the review desk](../prototypes/pc15/screens/desk-1440-light.png)](../prototypes/pc15/screens/desk-1440-light.png)

1. Select **Northbank Print**. Compare the order and delivery evidence, then choose **Release to payment queue**. Return to the list to see the next stage. The practice desk moves no money.
2. Find **Noor Hamid** and choose **Record consent**. The case advances to identity and address checks. Try a row action without first opening the detail.
3. Stop the server and open the same durable profile again. Sign in as the same person to see the saved decisions.

| Check the invoice | Resume a saved decision |
| --- | --- |
| [![Compare quantities before releasing an invoice](../prototypes/pc15/screens/variance-detail-1440-light.png)](../prototypes/pc15/screens/variance-detail-1440-light.png) | [![Restored decision stages in the durable desk](../prototypes/pc15/history/history-restored-1440-dark.png)](../prototypes/pc15/history/history-restored-1440-dark.png) |

## Launch a prepared five-role preview

Use the locally installed 0.5.2 candidate. Prepare the [human sale](../../examples/house-buying/signing/delivery/README.md#reproduce-the-webchat-portfolio) with `ROOT="$PROFILES/house-buying"` and the [assisted sale](../prototypes/pc17/firm-review/README.md#reproduce-locally) with `ROOT="$PROFILES/house-buying-assisted"`. Use separate receiver workspaces and free loopback ports. Keep the receivers running. The assisted sale also needs the two private adapters and local Gemma. Choose a private directory owned by your account with mode 0700 for `PROFILES`.

Run one command per terminal. The CLI opens a tab for each party. Use `--no-open` to sign in manually with the codes printed in an interactive terminal. Stop a gateway with Ctrl+C. Relaunching a name continues its private sale until the signed fixture expires. Prepare fresh profiles to start over.

```sh
fastgentic demo run house-buying --local-profiles "$PROFILES"
fastgentic demo run house-buying-assisted --local-profiles "$PROFILES"
```

You can set `FASTGENTIC_LOCAL_PROFILES` in a dedicated terminal to omit the flag. Unset it before using installed public demos. A missing local profile stops the launch. Private mode cannot select a published version or resume a registry session.

Try **My matters** → **18 Willow Avenue** → **Your actions** as the buyer’s conveyancer. Review the mortgage summary. The AI finding leaves the task open until you record your decision. Check the action list again in the same case.

| Human review | Assisted review |
| --- | --- |
| [![Review the mortgage summary](screens/manual-review-phone.png)](screens/manual-review.png) | [![Check the fee allowance](screens/firm-buyer-phone.png)](screens/firm-buyer.png) |

## One property, five people

The screens below come from a local synthetic sale using the shared webchat and signed Fastgentic applications. The [published house-buying website](../../README.md#buy-or-sell-a-home) has a different interface. Use the [extended portfolio fixture](../../examples/house-buying/signing/delivery/README.md#reproduce-the-webchat-portfolio) with a signed receiver and the generated sample files. The default 30-sale test seed omits these requests and earlier revisions. Keep real documents out of the exercise.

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

[Prepare the local five-role prototype](../prototypes/pc17/firm-review/README.md)
· [Buyer’s firm on a phone](screens/firm-buyer-phone.png)
· [Seller’s firm on a phone](screens/firm-seller-phone.png)

This source prototype uses two firm-scoped analysts on demand. They read
signed excerpts from selected synthetic revisions. Autonomous queue pickup
and analysis of new uploads are still in development.

## Give a digital worker one check

Open the [digital practice workspace](../prototypes/pc17/qualification.md) and select **18 Willow Avenue**. Choose **Run checks**. The local worker compares the title references. The signed flow checks funding and waits for the buyer to agree or defer. Next, try **6 Mill Lane** to see what happens when proof of a gift is missing.

| Authorise the check | Decide after the result |
| --- | --- |
| [![Buyer instruction before a digital check](screens/digital-before.png)](screens/digital-before.png) | [![Exchange consent remains with the buyer after the worker reports](screens/digital-after.png)](screens/digital-after.png) |

This separate exercise uses four synthetic files and one practice identity. Willow Avenue has a different price here. It demonstrates local inference and human consent. Independent digital firms operating on the five-person sale are still in development.

## Sign in to a prepared local workspace

The source CLI opens a tab or window for each verified participant when run in a private interactive terminal with the local webchat profile. Each tab uses its own one-time ticket. Keep the terminal open. To sign in manually, add `--no-open`, open the printed address, and paste the matching **Invite code** into a new tab. No email service or invitation file is required. Keep codes out of screenshots and logs.

To change the layout, compare the [workspace JSON](../../examples/house-buying/portfolio/workspace.json) with the [shared section contract](../../sdk/embed/README.md#actions-beneath-a-summary). Changing a label never grants access to a task.
