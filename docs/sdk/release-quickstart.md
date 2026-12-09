# Embedded SDK release quickstart for macOS arm64

Use a matching CLI and SDK kit with `fastgentic sdk serve --help` and `fastgentic-sdk/profile.json`. Earlier kits have a different layout. Use the Fastgentic CLI archive and companion SDK archive supplied by your release operator. Verify each SHA-256 against the digest received from that operator through a trusted channel. Extract both into a fresh directory and put the CLI archive's bin directory on PATH. Keep libexec beside bin. Install Node 24 with npm for frontend development. The native CLI starts the bundled backend. The kit includes the qualified runtime, prebuilt example WASMs, packed SDKs and upstream native template. npm needs registry access or a populated package cache for third-party dependencies.

From the directory containing the extracted fastgentic-sdk folder, start the local example:

```sh
fastgentic sdk serve fastgentic-sdk --token-file demo-token
```

Open the loopback address printed by the server. Read demo-token locally and enter it in the access-token field. Choose **Look up node** in the assistant or **Read topology record** in the workspace. Both return field-tech for edge-a. Close the server with Ctrl-C after testing.

To run a headless client from a second terminal in the same directory:

```sh
FASTGENTIC_TOKEN_FILE=demo-token node fastgentic-sdk/headless.mjs edge-a
```

To build the web starter and install the bare native starter:

```sh
fastgentic sdk init my-web --target react --packages fastgentic-sdk/packages
(cd my-web && npm install --ignore-scripts && npm run build)
fastgentic sdk init my-mobile --target react-native --packages fastgentic-sdk/packages
(cd my-mobile && npm install --ignore-scripts)
```

Stop the original server and use the generated web project:

```sh
fastgentic sdk serve fastgentic-sdk --web-assets my-web --token-file demo-token
```

If a token file already exists, choose a fresh path. Use a new output directory for each starter. The default endpoint is http://127.0.0.1:49414. Native builds additionally require platform SDKs. On Android forward port 49414 with adb reverse before starting the application. See the [mobile qualification record](../evidence/PR-14.md) for platform coverage.
