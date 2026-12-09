# Embed the network assistant

Follow the [SDK archive quickstart](release-quickstart.md) to start the signed network application and create the web or native starter. The demo uses synthetic topology data and binds to loopback.

**Web.** Open http://127.0.0.1:49414, enter the value of demo-token in the local access-token field, leave the node as edge-a and choose **Look up node**. The result contains `{"engineer":"field-tech","link":"down","node":"edge-a"}`. The token stays in page memory. The [example shell](../../examples/embedded-react/app.jsx) owns the inputs. FastgenticProvider accepts the endpoint and an asynchronous token callback.

**Headless.** In a second terminal beside the extracted SDK kit:

```sh
FASTGENTIC_TOKEN_FILE=demo-token node fastgentic-sdk/headless.mjs edge-a
```

The [Node example](../../examples/embedded-headless/run.mjs) reads the token file and iterates the typed response with `client.runAgent()`. Each request supplies its own thread ID and run ID. Ctrl-C in the server terminal closes the endpoint and removes the fixture token file. Use a new token-file path if an earlier process was force-killed.

**React Native.** The [screen](../../examples/embedded-react-native/App.jsx) receives its endpoint, access-token callback and run-ID generator from the host application. It uses native controls. Run `cd sdk && node tests/bundle-native.cjs` to compile both platform bundles. Device startup, mobile streaming and background recovery need device qualification. A device connecting over a network needs HTTPS.

Read the [React integration](react.md), [React Native compatibility](react-native.md), [headless API](api-reference.md), [authentication](authentication.md), [execution lifecycle](lifecycle.md), [custom presentation](custom-components.md) and [troubleshooting](troubleshooting.md) guides for the individual APIs and their qualification status.
