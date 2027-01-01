# Assisted house buying

Follow the [assisted sale walkthrough](../../docs/demos/webchat.md#try-the-same-sale-with-two-ai-analysts).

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

A conflicting document or submission finding stops the sale and requests
a manual review from the assigned conveyancer. A conflicting terms finding
uses revision 2 of the memorandum. The simulation leaves the review unanswered.
Inspect the current case before taking further action.
The installed gateway coordinates the sale. Keep the participants signed in
so each step has a current session. Closing a tab can leave the next action
waiting for that participant. Rejoin the same running workspace to see
progress. After a gateway restart the records survive and the simulation
cannot start again in that session. Use a fresh session for a new demonstration.
Use **house-buying** for the manual walkthrough.

## Run the signed version 2 package

The [descriptor](demo.json) selects a separate signed application. Choose local Ollama explicitly or supply a hosted model and any required credential through the settings document. See [prepare and verify](../../docs/operations/self-describing-demos.md) for offline use and recovery. The published package may differ from this local candidate.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/house-buying-assisted/demo.json
fastgentic demo run house-buying-assisted
```
