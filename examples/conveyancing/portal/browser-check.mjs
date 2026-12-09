// Exercise independent authenticated browser contexts using the actual signed deployment.
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { readFileSync, mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
const sdk = createRequire(
  new URL("../../../sdk/package.json", import.meta.url),
);
const { chromium } = sdk("playwright");
if (!process.argv[2])
  throw Error(
    "Usage: node examples/conveyancing/portal/browser-check.mjs PRIVATE_WORKSPACE",
  );
const work = resolve(process.argv[2]);
const server = spawn(
  "fastgentic",
  [
    "sdk",
    "serve",
    join(work, "coordinator"),
    "--web-assets",
    join(work, "web"),
    "--port",
    "0",
    "--principal-digests",
    join(work, "principal-digests.json"),
    "--token-file",
    join(work, "operator.token"),
  ],
  { stdio: ["ignore", "pipe", "inherit"] },
);
const exited = once(server, "exit");
let browser;
try {
  const url = await Promise.race([
    once(server.stdout, "data", { signal: AbortSignal.timeout(30000) }).then(
      ([v]) => v.toString().trim(),
    ),
    exited.then(() => {
      throw Error("Gateway exited before startup");
    }),
  ]);
  assert.match(url, /^http:\/\/127\.0\.0\.1:\d+$/);
  browser = await chromium.launch(
    process.env.PLAYWRIGHT_CHANNEL
      ? { channel: process.env.PLAYWRIGHT_CHANNEL }
      : {},
  );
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
          : { width: 1280, height: 800 },
    });
    const page = await ctx.newPage();
    page.on("pageerror", (err) => errors.push(err.message));
    await page.goto(url);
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
    await page.screenshot({ path: join(screenshotDir, role + ".png") });
  }
  await buyer.getByRole("button", { name: "Sign out" }).click();
  await buyer.getByLabel("Role credential").waitFor();
  assert.equal(
    await buyer.getByText("£625,000.00", { exact: true }).count(),
    0,
  );
  assert.deepEqual(errors, []);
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
} finally {
  try {
    await browser?.close();
  } finally {
    if (server.exitCode === null && server.signalCode === null) {
      server.kill("SIGINT");
      const timer = setTimeout(() => server.kill("SIGKILL"), 5000);
      try {
        await exited;
      } finally {
        clearTimeout(timer);
      }
    }
  }
}
