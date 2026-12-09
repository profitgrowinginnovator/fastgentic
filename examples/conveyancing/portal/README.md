# Willow Avenue intake

Use the candidate CLI on this branch and the PR-17 compiled example assets. This local profile opens one private case workspace. Every participant authenticates separately. Only the estate agent can record the initial offer.

From the checkout with Node 24 and the candidate CLI on PATH:

```sh
npm ci --prefix sdk
npm run build --prefix sdk
node examples/conveyancing/portal/prepare.mjs willow-private
node examples/conveyancing/portal/build.mjs willow-private/web
fastgentic sdk serve willow-private/coordinator --port 49418 --web-assets willow-private/web --principal-digests willow-private/principal-digests.json --token-file willow-private/operator.token
```

Open the printed loopback URL. Use the credential in `willow-private/credentials/estate_agent` and record the offer. In a separate browser context, sign in with the buyer credential and refresh the case. The same procedure works for the seller and both conveyancers. Sign out to revoke the current short-lived access token and clear the view. The operator token is for local administration. Keep the workspace directory private.

Ctrl-C stops the gateway. Reuse the same directory and serve command to reopen the signed deployment and its business records. A separate visitor needs a separately prepared directory and port. [PR-17 build prerequisites](../README.md)

The browser qualification starts and stops its own gateway. After building the SDK and web assets, run `node examples/conveyancing/portal/browser-check.mjs willow-private`. Install the pinned Playwright Chromium with `sdk/node_modules/.bin/playwright install chromium` or set `PLAYWRIGHT_CHANNEL=chrome` to use installed Google Chrome.
