# Assisted house buying

Follow the [assisted sale walkthrough](../../docs/demos/webchat.md#try-the-same-sale-with-two-ai-analysts).

In the 0.5.7 demo with CLI 0.5.5, keep all five tabs open in one browser profile.
In the estate agent tab, choose **Start simulation** for **18 Willow Avenue**.
Watch the activity in either firm’s tab. No other participant needs to click.

Two AI analysts check the supplied documents and client submissions.
The fictional participants follow separate, pre-authorised instructions for
the £625,000 offer and 12 January 2027 completion. They use disposable
signatures for the DOCX and PMD files, exchange evidence, verify the simulated
funds and record registration. No real consent, funds or registration are involved.

If a check fails, inspect the current case before taking further action.
Closing a tab interrupts coordination. The signed records survive a restart,
but the browser will not replay an interrupted sale. Use a fresh session for
a new demonstration. Use **house-buying** for the manual walkthrough.

## Run the signed version 2 package

The [descriptor](demo.json) selects a separate signed application. Choose local Ollama explicitly or supply a hosted model and any required credential through the settings document. See [prepare and verify](../../docs/operations/self-describing-demos.md) for offline use and recovery. Use Fastgentic 0.5.5 for the one-click package.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/house-buying-assisted/demo.json
fastgentic demo run house-buying-assisted
```
