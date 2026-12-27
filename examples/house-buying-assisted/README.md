# Assisted house buying

Follow the [assisted sale walkthrough](../../docs/demos/webchat.md#try-the-same-sale-with-two-ai-analysts).

The earlier 0.5.4 demo requires manual requests to the analysts. Each firm retains its own decision authority. In the one-click version, which requires Fastgentic 0.5.5, the estate agent starts both analysts once for 18 Willow Avenue. They handle four initial requests and check two additional submissions when the buyer uploads Buyer-contribution.pmd and the seller uploads Seller-fixtures.pmd. Each conveyancer can open their saved findings after restart and must record their own decisions. Other files require manual review. Only the enrolled bytes from the assigned submitter qualify for automatic analysis.

## Run the signed version 2 package

The [descriptor](demo.json) selects a separate signed application. Choose local Ollama explicitly or supply a hosted model and any required credential through the settings document. See [prepare and verify](../../docs/operations/self-describing-demos.md) for offline use and recovery. Use Fastgentic 0.5.5 for the one-click package.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/house-buying-assisted/demo.json
fastgentic demo run house-buying-assisted
```
