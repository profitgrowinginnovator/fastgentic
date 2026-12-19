// Exercise the connected native SDK against the real gateway using DOM-backed controls.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { FastgenticClient } from "../../../sdk/packages/client/dist/index.js";

const sdk = new URL("../../../sdk/", import.meta.url);
const require = createRequire(new URL("package.json", sdk));
const { build } = require("esbuild");
const { chromium } = require("playwright");
const [workspace, endpoint] = process.argv.slice(2);
if (!workspace || !endpoint)
  throw new Error("Supply the signed workspace and loopback gateway URL");
const token = readFileSync(join(workspace, "token"), "utf8").trim();
const operator = new FastgenticClient({
  endpoint,
  allowLocalHttp: true,
  getAccessToken: async () => token,
});
const record = await operator.invoke({
  application: "service",
  capability: "incident",
  input: { ticket: "Connected native handoff" },
});
assert.equal(record.status, "waiting");
const {
  outputFiles: [bundle],
} = await build({
  stdin: {
    contents: `
      import { createRoot } from "react-dom/client";
      import { FastgenticProvider, FastgenticExecutionPresentation } from "@fastgentic/react-native";
      const { token, execution } = window.fixture;
      let credential = token;
      const getAccessToken = async () => credential;
      const root = createRoot(document.getElementById("root"));
      let generation = 0;
      function render() {
        root.render(
          <FastgenticProvider endpoint={location.origin} allowLocalHttp getAccessToken={getAccessToken}>
            <FastgenticExecutionPresentation execution={execution} sessionKey={String(generation)} />
          </FastgenticProvider>
        );
      }
      window.changeSession = (nextToken) => {
        credential = nextToken;
        generation += 1;
        render();
      };
      render();
    `,
    loader: "tsx",
    resolveDir: fileURLToPath(sdk),
  },
  bundle: true,
  jsx: "automatic",
  write: false,
  plugins: [
    {
      name: "dom-backed-native-controls",
      setup(builder) {
        builder.onResolve({ filter: /^react-native$/ }, () => ({
          path: "native-controls",
          namespace: "fixture",
        }));
        builder.onLoad({ filter: /.*/, namespace: "fixture" }, () => ({
          loader: "jsx",
          resolveDir: fileURLToPath(sdk),
          contents: `
          export const Share = {};

          export const View = ({ children }) => <div>{children}</div>;
          export const Text = ({ children }) => <span>{children}</span>;
          export const Button = ({ title, onPress, disabled }) =>
            <button disabled={disabled} onClick={onPress}>{title}</button>;
        `,
        }));
        builder.onResolve({ filter: /^@json-render\/react-native$/ }, () => ({
          path: require.resolve("@json-render/react"),
        }));
      },
    },
  ],
});
const browser = await chromium.launch({
  executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE,
});
try {
  const page = await browser.newPage();
  await page.addInitScript(
    (fixture) => {
      globalThis.fixture = fixture;
      delete globalThis.TextEncoder;
    },
    {
      token,
      execution: record.execution,
    },
  );
  const address = new URL("/qualification", endpoint).href;
  await page.route(address, (route) =>
    route.fulfill({
      contentType: "text/html",
      body: '<main id="root"></main>',
    }),
  );
  await page.goto(address);
  await page.addScriptTag({ content: bundle.text });
  const acknowledge = page.getByRole("button", { name: "Acknowledge handoff" });
  await acknowledge.waitFor();
  const { foreign } = JSON.parse(
    readFileSync(join(workspace, "credentials.json"), "utf8"),
  );
  const login = await fetch(new URL("/local-access-token", endpoint), {
    method: "POST",
    headers: {
      Authorization: "Bearer " + foreign,
      "Content-Type": "application/json",
    },
    body: "{}",
  });
  assert.equal(login.status, 200);
  await page.evaluate(
    (value) => window.changeSession(value),
    (await login.json()).access_token,
  );
  await acknowledge.waitFor({ state: "hidden" });
  await page.getByText("The workspace connection was interrupted.").waitFor();
  await page.evaluate((value) => window.changeSession(value), token);
  await acknowledge.waitFor();
  const [action] = await Promise.all([
    page.waitForResponse(
      (response) => new URL(response.url()).pathname === "/presentation-action",
    ),
    acknowledge.click(),
  ]);
  assert.equal(action.status(), 200);
  const receipt = await action.json();
  assert.equal(receipt.execution, record.execution);
  assert.equal(receipt.status, "runnable");
  const completed = await operator.resume(
    record.execution,
    undefined,
    receipt.revision,
  );
  assert.equal(completed.status, "completed");
  await page.getByText("approve", { exact: true }).waitFor();
  console.log(
    "Connected native SDK cleared the prior actor’s view, then redeemed the owner’s signed offer and displayed durable completion.",
  );
} finally {
  await browser.close();
}
