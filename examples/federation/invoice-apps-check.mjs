// Exercise the signed invoice form from an independent MCP Apps host in Chromium.
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { readFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { appsClient, js, mimeType } from "./apps-host.mjs";
import { host } from "../conveyancing/deploy.mjs";
import { read } from "../travel/runtime.mjs";
import { native, release } from "../travel/runtime.mjs";
const sdk = createRequire(new URL("../../sdk/package.json", import.meta.url));
const { chromium } = sdk("playwright");
const [arg, mode] = process.argv.slice(2);
const gift = mode === "gift";
const toolName = gift ? "request_gift_review" : "validate",
  field = gift ? "request_review" : "approved";
if (!arg)
  throw Error(
    "Supply the signed workspace from examples/invoice/serve-mcp.mjs",
  );
const project = resolve(arg);
const connection = gift ? read(join(project, "gift-assistant.json")) : null;
const token =
  connection?.token ??
  (await readFile(join(project, ".fastgentic/mcp-token"), "utf8")).trim();
const url = new URL(
  gift ? "http://127.0.0.1:49551/mcp" : "http://127.0.0.1:49408/mcp",
);
if (gift) assert.equal(url.origin, connection.origin);
const { client, transport } = appsClient(url, token);
async function browserCheck() {
  let browser;
  try {
    await client.connect(transport);
    const tools = await client.listTools();
    const advertised = tools.tools.filter((t) => t._meta?.ui?.resourceUri);
    assert.deepEqual(
      advertised.map((t) => t.name).sort(),
      gift ? ["gift_request", toolName] : [toolName],
    );
    const uri = advertised.find((t) => t.name === toolName)._meta.ui
      .resourceUri;
    const {
      contents: [resource],
    } = await client.readResource({ uri });
    assert.equal(resource.mimeType, mimeType);
    assert.deepEqual(resource._meta.ui.csp, {
      connectDomains: [],
      resourceDomains: [],
    });
    const initial = await client.callTool({
      name: toolName,
      arguments: { [field]: false },
    });
    if (gift) assert.equal(initial.structuredContent?.state, "requested");
    else assert.equal(initial.isError, true);
    browser = await chromium.launch(
      process.env.PLAYWRIGHT_CHANNEL
        ? { channel: process.env.PLAYWRIGHT_CHANNEL }
        : {},
    );
    const page = await browser.newPage();
    const requests = [];
    await page.exposeBinding("callForm", async ({ frame }, params) => {
      assert.equal(frame, page.mainFrame());
      assert.equal(params.name, toolName);
      assert.deepEqual(params.arguments, { [field]: true });
      requests.push(params);
      return await client.callTool(params);
    });
    // Give the top document a real site while keeping the app iframe opaque.
    const hostPage = "http://127.0.0.1/qualification-host";
    await page.route("**/*", (route) =>
      route.request().url() === hostPage
        ? route.fulfill({
            contentType: "text/html",
            body: '<!doctype html><iframe title="Application form" sandbox="allow-scripts"></iframe>',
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
    await form
      .getByText(
        gift ? /"state":"requested"/ : "The capability declined this request.",
      )
      .waitFor();
    await form
      .getByLabel(
        gift
          ? "Ask the buyer to review this declaration"
          : "Invoice has approval",
      )
      .check();
    await form
      .getByRole("button", {
        name: gift ? "Send review request" : "Check approval",
      })
      .click();
    await form
      .getByText(gift ? /"state":"proposed"/ : '{"approved":true}')
      .waitFor();
    if (gift)
      await page.screenshot({ path: join(project, "gift-request-app.png") });
    assert.equal(requests.length, 1);
    await assert.rejects(
      client.callTool(requests[0]),
      /Stale or unauthorized action/i,
    );
    if (gift) {
      const statusUri = advertised.find((t) => t.name === "gift_request")._meta
        .ui.resourceUri;
      const {
        contents: [view],
      } = await client.readResource({ uri: statusUri });
      assert.equal(view.mimeType, mimeType);
      assert.deepEqual(view._meta.ui.csp, {
        connectDomains: [],
        resourceDomains: [],
      });
      const current = await client.callTool({
        name: "gift_request",
        arguments: {},
      });
      assert.equal(current.structuredContent.state, "proposed");
      await page.goto(hostPage);
      await page.addScriptTag({ content: js.outputFiles[0].text });
      await page.evaluate(
        ([html, result]) => window.attachForm(html, result),
        [view.text, current],
      );
      const status = page
        .frameLocator("iframe")
        .getByRole("status", { name: "Gift declaration status" });
      await status.waitFor();
      assert.equal(await status.textContent(), "Awaiting buyer consent");
      assert.equal(
        await page.frameLocator("iframe").getByRole("button").count(),
        0,
      );
      await page.screenshot({ path: join(project, "gift-status-app.png") });
      assert.equal(requests.length, 1);
      console.log(
        "Read-only StatusSummary@1 rendered the current private record through the official MCP Apps bridge.",
      );
    }
    console.log(
      gift
        ? "Official MCP Apps host rendered the isolated gift request form, requested buyer review, and rejected stale replay. Disclosure still requires separate buyer consent."
        : "Official MCP Apps host rendered the sandboxed signed invoice form, returned approved=true after a user action, and rejected its stale replay.",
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
  gift
    ? host(
        join(project, "buyerfunding"),
        "run",
        "gift_assistant",
        "gift_assistant",
        "adapter.mcp@1",
        { listen: url.host },
      )
    : native(join(release(), "fastgentic-host"), [
        "run",
        join(project, "deployment.json"),
        "operator",
        "mcp",
        "local.mcp@1",
        join(project, "input.json"),
      ]),
  browserCheck(),
]);
if (gift) assert.equal(listener.status, "completed");
assert.deepEqual(gift ? JSON.parse(listener.output_json) : listener, {
  calls: gift ? 3 : 2,
});
