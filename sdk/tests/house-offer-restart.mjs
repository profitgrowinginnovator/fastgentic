// Browser opens a signed buyer decision. After a real gateway restart the
// same buyer continues that execution over the SDK. No mutation is retried.
import { FastgenticClient } from "../packages/client/dist/index.js";
import { chromium } from "playwright";
import { join } from "node:path";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import assert from "node:assert/strict";
const [root, out, phase] = process.argv.slice(2);
assert(["open", "recover", "buyer", "seller"].includes(phase));
const read = (file) => readFileSync(join(root, file), "utf8").trim();
const endpoint = read("url");
assert.equal(new URL(endpoint).hostname, "127.0.0.1");
assert.equal(new URL(endpoint).protocol, "http:");
const role = phase === "seller" ? "seller" : "buyer";
const invitation = read("session/workspace/invitations/" + role);
const checkpoint = join(root, "pending-price.json");
const client = new FastgenticClient({
  endpoint,
  allowLocalHttp: true,
  getAccessToken: async () => {
    const response = await fetch(endpoint + "/local-access-token", {
      method: "POST",
      redirect: "error",
      headers: {
        Authorization: "Bearer " + invitation,
        "Content-Type": "application/json",
      },
      body: "{}",
      signal: AbortSignal.timeout(20000),
    });
    assert.equal(response.status, 200);
    return (await response.json()).access_token;
  },
});
const choices = ["Accept revised offer", "Decline revised offer"];
const check = (p) =>
  assert.deepEqual(p.actions.map((a) => a.label).sort(), choices);
if (phase === "recover") {
  const pending = JSON.parse(readFileSync(checkpoint));
  assert.notEqual(read("browser.pid"), pending.pid);
  const view = await client.presentation(pending.execution);
  check(view);
  assert.equal(view.applicationDigest, pending.digest);
  assert.equal(view.revision, pending.revision);
  const action = view.actions.find((a) => a.label === choices[0]);
  let state = await client.performPresentationAction(
    pending.execution,
    action.reference,
  );
  for (let i = 0; i < 8 && state.status === "runnable"; i++)
    state = await client.resume(state.execution, undefined, state.revision);
  assert.equal(state.status, "completed");
  assert.match(
    JSON.stringify(await client.presentation(pending.execution)),
    /Acceptance recorded/,
  );
  console.log("Recovered buyer decision on original execution and release");
} else {
  mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
  });
  try {
    const page = await browser.newPage({
      viewport: { width: 1440, height: 960 },
    });
    page.setDefaultTimeout(60000);
    const button = (name) => page.getByRole("button", { name, exact: true });
    await page.goto(endpoint);
    await page.getByLabel("Invitation file", { exact: true }).setInputFiles({
      name: "invitation",
      mimeType: "text/plain",
      buffer: Buffer.from(invitation),
    });
    await button("Open workspace").click();
    await page.getByText("Case overview", { exact: true }).waitFor();
    await page.waitForLoadState("networkidle");
    assert.equal(await button("Review signature").count(), 0);
    const [response] = await Promise.all([
      page.waitForResponse(
        (r) =>
          new URL(r.url()).pathname === "/invoke/matter_portfolio.price_review",
      ),
      button("Review revised offer").click(),
    ]);
    const { execution } = await response.json();
    for (const label of choices) await button(label).waitFor();
    await page
      .getByText("Revised offer · £625,000.00 · Revision 2", { exact: true })
      .waitFor();
    await page.screenshot({
      path: join(out, role + "-price.png"),
      fullPage: true,
    });
    const view = await client.presentation(execution);
    check(view);
    if (phase === "open") {
      assert(Number.isSafeInteger(view.revision));
      writeFileSync(
        checkpoint,
        JSON.stringify({
          pid: read("browser.pid"),
          execution,
          revision: view.revision,
          digest: view.applicationDigest,
        }),
        { mode: 0o600, flag: "wx" },
      );
      console.log("Buyer decision waiting for gateway restart");
    } else {
      await button(choices[0]).click();
      await page
        .getByText(
          role === "buyer" ? "Acceptance recorded" : "Both parties accepted",
          { exact: true },
        )
        .waitFor();
      console.log(role, "accepted revision 2");
    }
  } finally {
    await browser.close();
  }
}
