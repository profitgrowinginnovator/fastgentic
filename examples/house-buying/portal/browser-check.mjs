import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { readFileSync, mkdirSync, writeFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { recordGatewayTrace } from "./browser-trace.mjs";
import { withGateway } from "./browser-session.mjs";
if (!process.argv[2])
  throw Error(
    "Usage: node examples/house-buying/portal/browser-check.mjs PRIVATE_WORKSPACE",
  );
const work = resolve(process.argv[2]);
await withGateway(work, "coordinator", async (url, browser) => {
  const trace = recordGatewayTrace(url);
  const sessions = new Map(),
    errors = [];
  const seed = (role) => readFileSync(join(work, "credentials", role), "utf8");
  const screenshotDir = join(work, "screenshots");
  mkdirSync(screenshotDir, { recursive: true });
  for (const role of [
    "estate_agent",
    "buyer",
    "seller",
    "buyer_firm",
    "seller_firm",
  ]) {
    const ctx = await browser.newContext({
      viewport:
        role === "buyer"
          ? { width: 390, height: 844 }
          : role === "seller"
            ? { width: 768, height: 1024 }
            : { width: 1280, height: 800 },
    });
    const page = await ctx.newPage();
    trace.attach(page);
    page.setDefaultTimeout(30000);
    page.on("pageerror", (err) => errors.push(err.message));
    await page.goto(url);
    await page.keyboard.press("Tab");
    assert.equal(
      await page.locator(":focus").innerText(),
      "Skip to case workspace",
    );
    await page.keyboard.press("Enter");
    assert.equal(
      await page.locator(":focus").getAttribute("id"),
      "case-content",
    );
    await page.getByLabel("Role credential").fill(seed(role));
    await page.getByRole("button", { name: "Open workspace" }).click();
    await page.getByRole("heading", { name: "18 Willow Avenue" }).waitFor();
    assert.equal(
      await page.getByRole("button", { name: "Record accepted offer" }).count(),
      role === "estate_agent" ? 1 : 0,
    );
    sessions.set(role, page);
  }
  const buyer = sessions.get("buyer");
  const posted = async (page, path, key, data) =>
    page.evaluate(
      async ({ path, key, data }) => {
        const r = await fetch(path, {
          method: "POST",
          headers: {
            "Content-Type": "application/json",
            Authorization: "Bearer " + key,
          },
          body: JSON.stringify(data),
        });
        return { status: r.status, data: await r.json() };
      },
      { path, key, data },
    );
  const cred = await posted(buyer, "/local-access-token", seed("buyer"), {});
  const token = cred.data.access_token;
  assert.equal(
    (await posted(buyer, "/invoke/coordinator.create_case", token, {})).status,
    403,
  );
  assert.equal((await posted(buyer, "/agent", token, {})).status, 404);
  assert.equal(
    (await posted(buyer, "/local-access-token", token, {})).status,
    401,
  );
  assert.equal((await posted(buyer, "/logout", token, {})).status, 200);
  assert.equal((await posted(buyer, "/whoami", token, {})).status, 401);
  const estate = sessions.get("estate_agent");
  await estate.getByRole("button", { name: "Record accepted offer" }).click();
  for (const [role, page] of sessions) {
    if (role !== "estate_agent")
      await page.getByRole("button", { name: "Refresh case" }).click();
    await page
      .getByText("£625,000.00", { exact: true })
      .waitFor({ timeout: 180000 });
    assert.match(await page.locator("main code").innerText(), /^local-/);
    console.log(role, await page.locator("main code").innerText());
    assert.ok(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= window.innerWidth,
      ),
      "Case content must fit the viewport",
    );
    await page.screenshot({ path: join(screenshotDir, role + ".png") });
  }
  await buyer.bringToFront();
  await buyer.getByRole("button", { name: "Sign out" }).click();
  await buyer.getByLabel("Role credential").waitFor();
  assert.equal(
    await buyer.getByText("£625,000.00", { exact: true }).count(),
    0,
  );
  assert.deepEqual(errors, []);
  const saved = trace.snapshot();
  assert.ok(saved.traceEvents.some((e) => e.args.status === 403));
  assert.equal(new Set(saved.traceEvents.map((e) => e.tid)).size, 5);
  writeFileSync(
    join(screenshotDir, "intake-trace.json"),
    JSON.stringify(saved, null, 2) + "\n",
  );

  const db = new DatabaseSync(join(work, "coordinator/sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    assert.equal(
      db
        .prepare(
          "SELECT count(*) n FROM sale WHERE case_id='FG-CONV-001' AND price_pence=62500000",
        )
        .get().n,
      1,
    );
  } finally {
    db.close();
  }
});
