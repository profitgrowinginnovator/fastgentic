// Exercise the signed invoice form from an independent MCP Apps host in Chromium.
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { readFile } from "node:fs/promises";
import { join, resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { setTimeout as delay } from "node:timers/promises";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import { native, release } from "../travel/runtime.mjs";
const sdk = createRequire(new URL("../../sdk/package.json", import.meta.url));
const { chromium } = sdk("playwright");
const { build } = sdk("esbuild");
const [arg] = process.argv.slice(2);
if (!arg)
  throw Error(
    "Supply the signed workspace from examples/invoice/serve-mcp.mjs",
  );
const project = resolve(arg);
const mimeType = "text/html;profile=mcp-app";
const token = (
  await readFile(join(project, ".fastgentic/mcp-token"), "utf8")
).trim();
const url = new URL("http://127.0.0.1:49408/mcp");
const deadline = AbortSignal.timeout(90000);
const transport = new StreamableHTTPClientTransport(url, {
  requestInit: {
    headers: { Authorization: "Bearer " + token },
    redirect: "error",
  },
  fetch: async (input, init) => {
    assert.equal(new URL(input).href, url.href);
    while (!deadline.aborted) {
      try {
        return await fetch(input, {
          ...init,
          signal: AbortSignal.any([
            deadline,
            ...(init.signal ? [init.signal] : []),
          ]),
        });
      } catch (error) {
        if (error.cause?.code !== "ECONNREFUSED") throw error;
        await delay(80, undefined, { signal: deadline });
      }
    }
    throw Error("Invoice endpoint timed out");
  },
});
const client = new Client(
  { name: "independent-browser-host", version: "1" },
  {
    capabilities: {
      extensions: { "io.modelcontextprotocol/ui": { mimeTypes: [mimeType] } },
    },
  },
);
const js = await build({
  stdin: {
    contents: `
  import {AppBridge,PostMessageTransport} from "@modelcontextprotocol/ext-apps/app-bridge";
  window.attachForm=async function(html,initial){
    const frame=document.querySelector("iframe");
    const bridge=new AppBridge(null,{name:"Independent invoice host",version:"1"},{serverTools:{}});
    bridge.oncalltool=params=>window.callInvoice(params);
    bridge.oninitialized=()=>bridge.sendToolResult(initial);
    await bridge.connect(new PostMessageTransport(frame.contentWindow,frame.contentWindow));
    frame.srcdoc=html;
  }`,
    resolveDir: dirname(fileURLToPath(import.meta.url)),
  },
  bundle: true,
  write: false,
  platform: "browser",
  format: "iife",
});
async function browserCheck() {
  let browser;
  try {
    await client.connect(transport);
    const tools = await client.listTools();
    assert.deepEqual(
      tools.tools.map((tool) => tool.name),
      ["validate"],
    );
    const uri = tools.tools[0]._meta.ui.resourceUri;
    const {
      contents: [resource],
    } = await client.readResource({ uri });
    assert.equal(resource.mimeType, mimeType);
    assert.deepEqual(resource._meta.ui.csp, {
      connectDomains: [],
      resourceDomains: [],
    });
    const initial = await client.callTool({
      name: "validate",
      arguments: { approved: false },
    });
    assert.equal(initial.isError, true);
    browser = await chromium.launch(
      process.env.PLAYWRIGHT_CHANNEL
        ? { channel: process.env.PLAYWRIGHT_CHANNEL }
        : {},
    );
    const page = await browser.newPage();
    const requests = [];
    await page.exposeBinding("callInvoice", async ({ frame }, params) => {
      assert.equal(frame, page.mainFrame());
      assert.equal(params.name, "validate");
      assert.deepEqual(params.arguments, { approved: true });
      requests.push(params);
      return await client.callTool(params);
    });
    // Give the top document a real site while keeping the app iframe opaque.
    const hostPage = "http://127.0.0.1/qualification-host";
    await page.route("**/*", (route) =>
      route.request().url() === hostPage
        ? route.fulfill({
            contentType: "text/html",
            body: '<!doctype html><iframe title="Invoice check" sandbox="allow-scripts"></iframe>',
          })
        : route.abort(),
    );
    await page.goto(hostPage);
    await page.addScriptTag({ content: js.outputFiles[0].text });
    await page.evaluate(
      ([html, first]) => window.attachForm(html, first),
      [resource.text, initial],
    );
    const form = page.frameLocator("iframe");
    await form.getByText("The capability declined this request.").waitFor();
    await form.getByLabel("Invoice has approval").check();
    await form.getByRole("button", { name: "Check approval" }).click();
    await form.getByText('{"approved":true}', { exact: true }).waitFor();
    assert.equal(requests.length, 1);
    await assert.rejects(
      client.callTool(requests[0]),
      /Stale or unauthorized action/i,
    );
    console.log(
      "Official MCP Apps host rendered the sandboxed signed invoice form, returned approved=true after a user action, and rejected its stale replay.",
    );
  } finally {
    await browser?.close();
    try {
      if (transport.sessionId) await transport.terminateSession();
    } finally {
      await client.close();
    }
  }
}
const [listener] = await Promise.all([
  native(join(release(), "fastgentic-host"), [
    "run",
    join(project, "deployment.json"),
    "operator",
    "mcp",
    "local.mcp@1",
    join(project, "input.json"),
  ]),
  browserCheck(),
]);
assert.deepEqual(listener, { calls: 2 });
