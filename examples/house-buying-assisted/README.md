# Assisted house buying

Follow the [assisted sale walkthrough](../../docs/demos/webchat.md#try-the-same-sale-with-two-ai-analysts).

## Version 2 candidate

The [descriptor](demo.json) selects a separate signed application. Choose local Ollama explicitly or supply a hosted model and any required credential through the settings document. See [prepare and verify](../../docs/operations/self-describing-demos.md) for offline use and recovery. After publication, run the following commands.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/house-buying-assisted/demo.json
fastgentic demo run house-buying-assisted
```
