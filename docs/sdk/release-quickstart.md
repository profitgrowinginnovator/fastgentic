# Embedded SDK release quickstart for macOS arm64

Use the Fastgentic CLI archive and companion SDK archive supplied by your release operator. Verify each SHA-256 against the digest received from that operator through a trusted channel. Extract both into a fresh directory and put the CLI archive's bin directory on PATH. Keep libexec beside bin. Install Python 3.11+, OpenSSL 3 and Node 24 with npm. The kit includes the qualified runtime, prebuilt example WASMs, packed SDKs and upstream native template. npm needs registry access or a populated package cache for third-party dependencies.

From the directory containing the extracted fastgentic-sdk folder, start the local example:

```sh
python3 fastgentic-sdk/start.py --token-file demo-token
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
python3 fastgentic-sdk/start.py --web-assets my-web --token-file demo-token
```

If a token file already exists, choose a fresh path. Use a new output directory for each starter. The default endpoint is http://127.0.0.1:49414. Native builds additionally require platform SDKs. On Android forward port 49414 with adb reverse before starting the application. Native device qualification remains open.
