// Isolated browser/HTTP fixture qualification, not signed WASM integration evidence.
import { build } from "esbuild";
import { chromium } from "playwright";
import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
const sdk = fileURLToPath(new URL("../", import.meta.url));
const bundle = await build({
  stdin: {
    contents: `
    import React, {useState} from 'react';
    import {createRoot} from 'react-dom/client';
    import {FastgenticProvider, FastgenticExecutionInspector} from '@fastgentic/react';
    const first = async () => 'owner'; const second = async () => 'other';
    function App() {
      const [other, setOther] = useState(false);
      const [execution, setExecution] = useState('invoice');
      return <><button onClick={() => setOther(true)}>Switch principal</button>
        <button onClick={() => setExecution('network')}>Inspect network</button>
        <FastgenticProvider endpoint="https://inspection.test" getAccessToken={other ? second : first}>
          <FastgenticExecutionInspector execution={execution} spec={{component:'ExecutionDetail@1', title:'Execution inspector'}} />
        </FastgenticProvider></>;
    }
    createRoot(document.getElementById('root')).render(<App />);
  `,
    loader: "tsx",
    resolveDir: sdk,
  },
  bundle: true,
  write: false,
  format: "iife",
  platform: "browser",
  jsx: "automatic",
});
const browser = await chromium.launch({ headless: true });
try {
  const page = await browser.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  let reads = 0;
  await page.route("https://inspection.test/**", async (route) => {
    const request = route.request();
    if (request.url() === "https://inspection.test/")
      return route.fulfill({
        contentType: "text/html",
        body: '<div id="root"></div>',
      });
    assert.equal(new URL(request.url()).pathname, "/effects");
    const query = request.postDataJSON();
    reads++;
    if (request.headers().authorization === "Bearer other")
      return route.fulfill({
        status: 404,
        contentType: "application/json",
        body: "{}",
      });
    assert.equal(request.headers().authorization, "Bearer owner");
    return route.fulfill({
      contentType: "application/json",
      body: JSON.stringify({
        revision: 3,
        more: false,
        effects: [
          {
            id: query.execution + "-effect",
            target: "records",
            state: "receipt",
            fields: { secret: "must-not-render" },
          },
        ],
      }),
    });
  });
  await page.goto("https://inspection.test/");
  await page.addScriptTag({ content: bundle.outputFiles[0].text });
  await page
    .getByRole("cell", { name: "invoice-effect", exact: true })
    .waitFor();
  assert.equal(await page.getByText("must-not-render").count(), 0);
  await page
    .getByRole("button", { name: "Inspect network", exact: true })
    .click();
  await page
    .getByRole("cell", { name: "network-effect", exact: true })
    .waitFor();
  assert.equal(
    await page.getByText("invoice-effect", { exact: true }).count(),
    0,
  );
  await page
    .getByRole("button", { name: "Refresh inspection", exact: true })
    .click();
  await page
    .getByRole("cell", { name: "network-effect", exact: true })
    .waitFor();
  await page
    .getByRole("button", { name: "Switch principal", exact: true })
    .click();
  await page.getByRole("alert").waitFor();
  assert.equal(await page.getByRole("table").count(), 0);
  assert.equal(
    await page.getByText("network-effect", { exact: true }).count(),
    0,
  );
  assert.ok(reads >= 4);
  assert.deepEqual(errors, []);
  console.log(
    "PASS: authenticated fixture reads, refresh, execution switch, principal switch purge, denial, redaction; no page errors.",
  );
} finally {
  await browser.close();
}
