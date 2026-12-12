import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { readFileSync, mkdirSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import { read } from "../travel/runtime.mjs";
import { host } from "../house-buying/deploy.mjs";
import { withGateway } from "../house-buying/portal/browser-session.mjs";
import { query } from "./price-delivery.mjs";
import { sendDay } from "./send-day.mjs";
const [work, estate] = process.argv.slice(2).map((v) => resolve(v));
if (!estate)
  throw Error(
    "Supply SELLER_PORTAL ESTATE_PORTAL following the price agreement",
  );
const firm = join(work, "sellerfirm"),
  db = join(firm, "sql/business.sqlite"),
  { origin, token } = read(join(work, "date-assistant.json"));
const url = new URL("/mcp", origin);
assert.equal(url.origin, "http://127.0.0.1:49552");
const listener = host(
  firm,
  "run",
  "date_assistant",
  "date_assistant",
  "adapter.mcp@1",
  { listen: url.host },
);
async function suggest() {
  const signal = AbortSignal.timeout(45000);
  while (true) {
    try {
      const denied = await fetch(url, {
        method: "POST",
        headers: {
          Authorization:
            "Bearer " + read(join(work, "buyer-response-peer.json")).token,
        },
        body: "{}",
        signal,
      });
      assert.equal(denied.status, 403);
      break;
    } catch (e) {
      if (e.cause?.code !== "ECONNREFUSED") throw e;
      await delay(100, undefined, { signal });
    }
  }
  const client = new Client({
    name: "seller-calendar-assistant",
    version: "1",
  });
  const transport = new StreamableHTTPClientTransport(url, {
    requestInit: {
      headers: { Authorization: "Bearer " + token },
      redirect: "error",
    },
  });
  try {
    await client.connect(transport);
    assert.deepEqual(
      (await client.listTools()).tools.map((t) => t.name).sort(),
      ["current_date_instruction", "suggest_client_day"],
    );
    const call = (name, args) => client.callTool({ name, arguments: args });
    await assert.rejects(call("share_completion_day", {}));
    const current = (await call("current_date_instruction", {}))
      .structuredContent;
    assert.equal(current.sequence, 0);
    const prompt = {
      revision: current.revision,
      sequence: current.sequence + 1,
      day: 32,
    };
    await assert.rejects(call("suggest_client_day", { ...prompt, day: 366 }));
    const result = (await call("suggest_client_day", prompt)).structuredContent;
    assert.equal(result.day, 32);
    assert.equal(result.sequence, 1);
  } finally {
    try {
      await transport.terminateSession();
    } finally {
      await client.close();
    }
  }
}
const [, served] = await Promise.all([suggest(), listener]);
assert.equal(served.status, "completed");
assert.equal(query(db, "SELECT count(*) n FROM client_date").n, 0);
let id;
await withGateway(work, "sellerfirm", async (gateway, browser) => {
  const ctx = await browser.newContext(),
    page = await ctx.newPage();
  page.setDefaultTimeout(90000);
  try {
    await page.goto(gateway);
    await page
      .getByLabel("Role credential")
      .fill(readFileSync(join(work, "credentials/seller"), "utf8"));
    await page.getByRole("button", { name: "Open workspace" }).click();
    const pane = page.getByRole("region", {
      name: "Completion day instruction",
    });
    await pane
      .getByRole("button", { name: "Review assistant’s suggested day" })
      .click();
    await pane.getByText(/Your assistant suggests case day 32/).waitFor();
    assert.equal(await pane.getByLabel("Proposed case day").inputValue(), "32");
    mkdirSync(join(work, "screenshots"), { recursive: true });
    await pane.screenshot({
      path: join(work, "screenshots/seller-assistant-day.png"),
    });
    await pane
      .getByRole("button", { name: "Share day with estate firm" })
      .click();
    const receipt = pane.getByRole("status");
    await receipt.waitFor();
    id = /local-[0-9]+-[0-9]+/.exec(await receipt.innerText())[0];
  } finally {
    await ctx.close();
  }
});
const receive = async () => {
  for (let n = 0; n < 2; n++)
    assert.equal(
      (
        await host(
          join(estate, "estatefirm"),
          "run",
          "seller_calendar",
          "seller_calendar",
          "adapter.a2a@1",
          { listen: "127.0.0.1:49550" },
        )
      ).status,
      "completed",
    );
};
const [receipt] = await Promise.all([
  sendDay(firm, "seller", id, join(estate, "seller_calendar.json")),
  receive(),
]);
assert.equal(receipt.day, 32);
assert.equal(query(db, "SELECT count(*) n FROM client_date").n, 1);
console.log(
  "Seller assistant suggested day 32. No date instruction existed until the seller reviewed and shared it in Chromium. Human execution",
  id,
  "estate A2A receipt",
  receipt.date_id,
);
