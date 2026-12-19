# RD-9 workspace prototype

This offline prototype exercises a reusable React workspace with the RD-8
JSON-render catalogue. The preview switcher runs procurement and service-desk
fixtures through the same workspace shell and bundle. Each host starts with
its own sample user and resets the local conversation state when switched.

From `sdk`, build the SDK and prototype with:

```sh
npm run build
node prototypes/rd9/build.mjs ../target/rd9-prototype
```

Open `../target/rd9-prototype/index.html` in a browser. Use the preview controls
to switch hosts, try the compact layout and change the theme. To run the browser
checks with an installed Chromium, set `PLAYWRIGHT_CHROMIUM_EXECUTABLE` and run:

```sh
node prototypes/rd9/check.mjs ../target/rd9-prototype
```

The prototype uses in-memory fixtures. Attachments display their names locally,
replies stream from sample text, and review actions update the sample card and
task list. Session authentication, file transfer, gateway streaming and durable
resume are implementation gates in PR-RD-9.

The two hosts share their presentation JSON with the signed browser
examples. [Invoice INV-2026-1042](fixtures/invoice.json) shows billing
details, line items, VAT and the amount due. [Incident INC-1048](fixtures/service-desk.json)
shows customer impact, recovery status, the next shift’s checks and a
recovery timeline. Both use sample records and existing catalogue
components.
