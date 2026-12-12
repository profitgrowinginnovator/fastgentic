import { gunzipSync } from "node:zlib";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";
import { host } from "../house-buying/deploy.mjs";
import { read } from "../travel/runtime.mjs";
import { query } from "./price-delivery.mjs";
import { appsClient, js, mimeType } from "./apps-host.mjs";
const { chromium } = createRequire(
  new URL("../../sdk/package.json", import.meta.url),
)("playwright");
const [workspace, kind] = process.argv.slice(2);
if (!workspace || !["price", "date"].includes(kind))
  throw Error(
    "Supply BUYER_PORTAL price or SELLER_PORTAL date after the human price check",
  );
const work = resolve(workspace),
  date = kind === "date",
  route = date ? "date_assistant" : "price_reader",
  firm = join(work, date ? "sellerfirm" : "buyerfunding");
const { origin, token } = read(
  join(work, route.replaceAll("_", "-") + ".json"),
);
assert.equal(origin, "http://127.0.0.1:" + (date ? "49552" : "49554"));
const url = new URL("/mcp", origin),
  { client, transport } = appsClient(url, token);
const name = date ? "current_date_instruction" : "compare_estate_offer";
async function test() {
  let browser;
  try {
    await client.connect(transport);
    const { tools } = await client.listTools();
    assert.deepEqual(
      tools.map((t) => t.name).sort(),
      date ? ["current_date_instruction", "suggest_client_day"] : [name],
    );
    const {
      contents: [resource],
    } = await client.readResource({
      uri: tools.find((t) => t.name === name)._meta.ui.resourceUri,
    });
    assert.equal(resource.mimeType, mimeType);
    const packed = Buffer.from(
      /data-bundle="([A-Za-z0-9+/=]+)"/.exec(resource.text)[1],
      "base64",
    );
    assert.ok(packed.length <= 256 * 1024);
    const executable = gunzipSync(packed, { maxOutputLength: 1024 * 1024 });
    const loader = /<script>([\s\S]*)<\/script>/i.exec(resource.text)[1];
    for (const bytes of [executable, loader]) {
      const hash = createHash("sha256").update(bytes).digest("base64");
      assert.ok(resource.text.includes("'sha256-" + hash + "'"));
    }
    assert.equal(
      resource.uri,
      tools.find((t) => t.name === name)._meta.ui.resourceUri,
    );
    assert.deepEqual(resource._meta.ui.csp, {
      connectDomains: [],
      resourceDomains: [],
    });
    const record = await client.callTool({ name, arguments: {} });
    assert.ok(!record.isError);
    const row = record.structuredContent;
    browser = await chromium.launch(
      process.env.PLAYWRIGHT_CHANNEL
        ? { channel: process.env.PLAYWRIGHT_CHANNEL }
        : {},
    );
    const page = await browser.newPage();
    let actions = 0;
    await page.exposeBinding("callForm", async ({ frame }, params) => {
      assert.equal(frame, page.mainFrame());
      assert.ok(date);
      assert.equal(params.name, "suggest_client_day");
      assert.deepEqual(params.arguments, {
        day: 32,
        sequence: row.sequence + 1,
        revision: row.revision,
      });
      actions++;
      return client.callTool(params);
    });
    const address = "http://127.0.0.1/catalogue-host";
    await page.route(address, (r) =>
      r.fulfill({
        contentType: "text/html",
        body: '<iframe style="width:760px;height:520px" sandbox="allow-scripts allow-forms" title="Firm workspace"></iframe>',
      }),
    );
    await page.goto(address);
    await page.addScriptTag({ content: js.outputFiles[0].text });
    await page.evaluate(
      ([html, first]) => window.attachForm(html, first),
      [resource.text, record],
    );
    const pane = page.frameLocator("iframe");
    if (date) {
      assert.equal(row.sequence, 0);
      await pane.getByLabel("Suggest a case day").fill("32");
      await pane.getByRole("button", { name: "Request seller review" }).click();
      await pane.getByText("Suggestion sent for human review.").waitFor();
      await pane.getByText("Case day 32", { exact: true }).waitFor();
      assert.equal(
        query(
          join(firm, "sql/business.sqlite"),
          "SELECT count(*) n FROM client_date",
        ).n,
        0,
      );
    } else {
      assert.equal(row.accepted_price, 62500000);
      assert.equal(row.proposed_price, 61500000);
      await pane.getByText("£625,000.00", { exact: true }).waitFor();
      await pane.getByText("£615,000.00", { exact: true }).waitFor();
      assert.equal(await pane.getByRole("button").count(), 0);
    }
    await page.screenshot({ path: join(work, kind + "-catalogue.png") });
    assert.equal(actions, date ? 1 : 0);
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
  host(firm, "run", route, route, "adapter.mcp@1", { listen: url.host }),
  test(),
]);
assert.equal(listener.status, "completed");
assert.equal(JSON.parse(listener.output_json).calls, date ? 2 : 1);
console.log(
  date
    ? "Official MCP Apps host rendered DateNegotiator@1. One scoped suggestion, zero human date instructions."
    : "Official MCP Apps host rendered OfferComparison@1 for the two signed prices. No action was offered.",
);
