# Assisted house buying

Follow the [assisted sale walkthrough](../../docs/demos/webchat.md#try-the-same-sale-with-two-ai-analysts).

The published demo requires manual requests to the analysts. Each firm retains its own decision authority. Automatic intake for both firms is still under development.

## Run the signed version 2 package

The [descriptor](demo.json) selects a separate signed application. Choose local Ollama explicitly or supply a hosted model and any required credential through the settings document. See [prepare and verify](../../docs/operations/self-describing-demos.md) for offline use and recovery. Use Fastgentic 0.5.4 for these commands.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/house-buying-assisted/demo.json
fastgentic demo run house-buying-assisted
```
