import { recoverGift } from "./recover-gift.mjs";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { host } from "../conveyancing/deploy.mjs";
import { read } from "../travel/runtime.mjs";
import { withGateway } from "../conveyancing/portal/browser-session.mjs";
import { query } from "./price-delivery.mjs";
if (!process.argv[2])
  throw Error("Supply a fresh buyer funding portal with its federation inbox");
const work = resolve(process.argv[2]),
  firm = join(work, "buyerfunding");
const { origin, token } = read(join(work, "gift-assistant.json"));
assert.equal(origin, "http://127.0.0.1:49551");
const fixture = readFileSync(
  new URL("../conveyancing/knowledge/documents/gift.md", import.meta.url),
);
const digest = createHash("sha256").update(fixture).digest("hex"),
  data_hex = fixture.toString("hex");
const url = new URL("/mcp", origin);
async function session(check) {
  const listen = host(
    firm,
    "run",
    "gift_assistant",
    "gift_assistant",
    "adapter.mcp@1",
    { listen: url.host },
  );
  const transport = new StreamableHTTPClientTransport(url, {
    requestInit: {
      headers: { Authorization: "Bearer " + token },
      redirect: "error",
    },
  });
  const client = new Client({ name: "buyer-gift-assistant", version: "1" });
  async function run() {
    const signal = AbortSignal.timeout(60000);
    while (true) {
      try {
        const r = await fetch(url, {
          method: "POST",
          headers: {
            Authorization:
              "Bearer " + read(join(work, "estate-circulation.json")).token,
          },
          body: "{}",
          signal,
        });
        assert.equal(r.status, 403);
        break;
      } catch (e) {
        if (e.cause?.code !== "ECONNREFUSED") throw e;
        await delay(100, undefined, { signal });
      }
    }
    try {
      await client.connect(transport);
      assert.deepEqual(
        (await client.listTools()).tools.map((t) => t.name).sort(),
        ["gift_request", "propose_gift", "request_gift_review", "submit_gift"],
      );
      await check((name, args = {}) =>
        client.callTool({ name, arguments: args }),
      );
    } finally {
      try {
        await transport.terminateSession();
      } finally {
        await client.close();
      }
    }
  }
  const [, response] = await Promise.all([run(), listen]);
  assert.equal(response.status, "completed");
}
function content(result, state) {
  assert.ok(!result.isError);
  assert.equal(result.structuredContent.state, state);
  assert.equal(result.structuredContent.digest, digest);
  assert.deepEqual(
    JSON.parse(result.content[0].text),
    result.structuredContent,
  );
  return result.structuredContent;
}
async function consent(actions) {
  await withGateway(work, "buyerfunding", async (gateway, browser) => {
    const ctx = await browser.newContext(),
      page = await ctx.newPage();
    page.setDefaultTimeout(90000);
    try {
      await page.goto(gateway);
      await page
        .getByLabel("Role credential")
        .fill(readFileSync(join(work, "credentials/buyer"), "utf8"));
      await page.getByRole("button", { name: "Open workspace" }).click();
      const pane = page.getByRole("region", {
        name: "Assistant document request",
      });
      await pane
        .getByRole("button", { name: "Check gift declaration request" })
        .click();
      await pane.getByText(digest, { exact: true }).waitFor();
      for (const action of actions) {
        await pane
          .getByRole("button", {
            name:
              action === "approved"
                ? "Allow this declaration to be shared"
                : "Revoke sharing",
          })
          .click();
        await pane
          .getByText(new RegExp("offer revision 1 · " + action + "$"))
          .waitFor();
        const receipt = await pane.getByRole("status").innerText();
        assert.match(receipt, /local-[0-9]+-[0-9]+/);
        console.log("Buyer", action, receipt);
      }
      mkdirSync(join(work, "screenshots"), { recursive: true });
      await pane.screenshot({
        path: join(work, "screenshots/buyer-gift-" + actions.at(-1) + ".png"),
      });
    } finally {
      await ctx.close();
    }
  });
}
await session(async (call) => {
  content(
    await call("gift_request"),
    process.argv[3] === "--after-review-request" ? "proposed" : "requested",
  );
  await assert.rejects(call("approve_gift_share", { digest }));
  await assert.rejects(call("gift_request", { case_id: "another-case" }));
  assert.equal(
    (await call("propose_gift", { digest: "0".repeat(64) })).structuredContent
      .state,
    "denied",
  );
  content(await call("propose_gift", { digest }), "proposed");
  assert.equal(
    (await call("submit_gift", { digest, data_hex })).structuredContent.state,
    "denied",
  );
});
await consent(["approved", "revoked"]);
await session(async (call) => {
  content(await call("gift_request"), "revoked");
  assert.equal(
    (await call("submit_gift", { digest, data_hex })).structuredContent.state,
    "denied",
  );
});
await consent(["approved"]);
await session(async (call) => {
  assert.equal(
    (await call("submit_gift", { digest, data_hex: "00" })).structuredContent
      .state,
    "denied",
  );
  const receipt = content(
    await call("submit_gift", { digest, data_hex }),
    "submitted",
  );
  assert.deepEqual(
    content(await call("submit_gift", { digest, data_hex }), "submitted"),
    receipt,
  );
  content(await call("gift_request"), "submitted");
});
const found = query(
  join(firm, "sql/business.sqlite"),
  "SELECT count(*) n,digest FROM gift_submission",
);
assert.equal(found.n, 1);
assert.equal(found.digest, digest);
console.log(
  "Assistant credential was denied human approval and case override. Unapproved, revoked and substituted evidence failed. Approved declaration submitted twice; one private gift record, digest",
  digest,
);
const task = await recoverGift(firm, "FG-CONV-001", 1);
assert.equal(await recoverGift(firm, "FG-CONV-001", 1), task);
assert.equal(
  query(
    join(firm, "workforce/workforce.db"),
    "SELECT count(*) n FROM offer WHERE case_id=? AND skill='gift-review'",
    "FG-CONV-001",
  ).n,
  1,
);
console.log(
  "Restart reconciled the authorised submission to one workforce review",
  task,
);
