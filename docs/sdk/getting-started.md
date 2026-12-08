# Embed the network assistant

For an installed release, follow the [SDK archive quickstart](release-quickstart.md). It includes the server, signed-profile WASMs and frontend packages. The instructions below build the same fixture from a maintainer checkout.

The developer fixture runs the signed network application with a synthetic SQLite topology and the signed AG-UI adapter. It requires the [network example build assets](../../examples/README.md), OpenSSL 3, Python 3.11+ and Node 24. The local server accepts one active invocation. It binds to loopback and creates a short-lived fixture token file readable by the current user.

From the repository root:

```sh
cd sdk
npm ci --ignore-scripts
npm test
node tests/build-examples.mjs
cd ..
python3 scripts/pr14/build-history.py
python3 scripts/pr14/demo.py --token-file target/pr-14/demo-token
```

**Web.** Open http://127.0.0.1:49414, enter the value of target/pr-14/demo-token in the local access-token field, leave the node as edge-a and choose **Look up node**. The result contains `{"engineer":"field-tech","link":"down","node":"edge-a"}`. The token stays in page memory. The [example shell](../../examples/embedded-react/app.jsx) owns the inputs. FastgenticProvider accepts the endpoint and an asynchronous token callback.

**Headless.** In a second terminal at the repository root:

```sh
FASTGENTIC_TOKEN_FILE=target/pr-14/demo-token node target/pr-14/headless.mjs edge-a
```

The [Node example](../../examples/embedded-headless/run.mjs) reads the token file and iterates the typed response with `client.runAgent()`. Each request supplies its own thread ID and run ID. Ctrl-C in the server terminal closes the endpoint and removes the fixture token file. Use a new token-file path if an earlier process was force-killed.

**React Native.** The [screen](../../examples/embedded-react-native/App.jsx) receives its endpoint, access-token callback and run-ID generator from the host application. It uses native controls. Run `cd sdk && node tests/bundle-native.cjs` to compile both platform bundles. Device startup, mobile streaming and background recovery need device qualification. A device connecting over a network needs HTTPS.

**Installable packages.** From sdk, run `python3 tests/pack.py` after the build to produce local npm tarballs in target/pr-14/packages. The test installs and type-checks isolated consumers. The packages have internal qualification names and no public registry release. [Compatibility and outstanding gates](../evidence/PR-14.md)

## Create a standalone project with the CLI

Use a Fastgentic CLI release with `fastgentic sdk init --help`. From the repository root, build the SDK packages once:

```sh
python3 scripts/pr14/build-history.py
(cd sdk && npm ci --ignore-scripts && npm test && python3 tests/pack.py)
fastgentic sdk init my-web --target react --packages target/pr-14/packages
(cd my-web && npm install --ignore-scripts && npm run build)
python3 scripts/pr14/demo.py --web-assets my-web --token-file target/pr-14/demo-token
```

Open the printed local URL. Enter the token and select **Read topology record** to invoke the signed application directly. Select **Look up node** to use the streaming assistant. Stop the server with Ctrl-C.

For a bare React Native project, download the matching upstream template into the package directory first. The CLI checks its SHA-512 before unpacking it.

```sh
npm pack @react-native-community/template@0.88.2 --pack-destination target/pr-14/packages --ignore-scripts
fastgentic sdk init my-mobile --target react-native --packages target/pr-14/packages
(cd my-mobile && npm install --ignore-scripts)
```

Start the local server as above. On an Android development machine with an attached emulator, run `adb reverse tcp:49414 tcp:49414` and then `npm run android` from my-mobile. On a Mac with full Xcode, CocoaPods and a simulator runtime, install the template's iOS pods and run `npm run ios`. Enter the local token on the native screen. Actual device streaming and secure resume remain qualification gates.

Read the [React integration](react.md), [React Native compatibility](react-native.md), [headless API](api-reference.md), [authentication](authentication.md), [execution lifecycle](lifecycle.md), [custom presentation](custom-components.md) and [troubleshooting](troubleshooting.md) guides for the individual APIs and their qualification status.
