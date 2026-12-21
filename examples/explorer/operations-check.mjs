import { generateKeyPairSync, sign } from "node:crypto";
import { verifyAuditCheckpoint } from "../../sdk/packages/client/dist/index.js";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { resolve, join } from "node:path";
import { readFileSync, mkdirSync } from "node:fs";
import { buildExplorer } from "./build.mjs";
import { serveExplorer } from "./adapter.mjs";
const { chromium } = createRequire(
  new URL("../../sdk/package.json", import.meta.url),
)("playwright");
const dir = resolve("target/pc02"),
  web = join(dir, "web"),
  tokenFile = join(dir, "token-" + process.pid),
  shots = join(dir, "screens");
mkdirSync(shots, { recursive: true });
await buildExplorer(web);
const server = await serveExplorer({
  web,
  tokenFile,
  sources: [
    {
      id: "signed",
      label: "Local operator",
      identity: "operator",
      route: "history",
      deployment: join(dir, "deployment.json"),
    },
  ],
});
let browser;
try {
  browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
  });
  const page = await browser.newPage();
  page.setDefaultTimeout(130000);
  page.on("response", (r) =>
    console.log(new URL(r.url()).pathname, r.status()),
  );
  page.on("pageerror", (e) => console.log(e.name, e.message.slice(0, 120)));
  await page.addInitScript({ path: process.env.AXE_PATH });
  await page.goto(server.url);
  await page
    .getByLabel("Inspector credential")
    .fill(readFileSync(tokenFile, "utf8"));
  const click = (name) =>
    page.getByRole("button", { name, exact: true }).first().click();
  await click("Open inspector");
  // Simulate one unavailable response, then recover against the real provider.
  await page.route(
    "**/operations",
    (route) => route.fulfill({ status: 503, body: "{}" }),
    { times: 1 },
  );
  await click("Open operations");
  await page.getByRole("alert").waitFor();
  await page.screenshot({ path: join(shots, "unavailable.png") });
  await click("Retry");
  await page.getByRole("status").waitFor();
  await page.screenshot({ path: join(shots, "loading.png") });
  await page.locator(".item").first().waitFor();
  const issues = [];
  async function capture(name) {
    await page.screenshot({ path: join(shots, name + ".png") });
    if (
      !(await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ))
    )
      issues.push(name + " overflow");
    const violations = await page.evaluate(async () =>
      (await window.axe.run()).violations.map((v) => [v.id, v.nodes[0].target]),
    );
    console.log(name, violations);
    if (violations.length) issues.push(name);
  }
  for (const width of [1440, 1024, 390, 320]) {
    await page.setViewportSize({ width, height: width < 400 ? 844 : 900 });
    await page.mouse.move(0, 0);
    await capture("overview-" + width);
    assert(
      await page
        .locator(".tick")
        .last()
        .evaluate((el) => el.offsetHeight < 24),
    );
    await click("Dark mode");
    await capture("dark-" + width);
    await click("Light mode");
    await page.mouse.move(0, 0);
    assert.deepEqual(
      await page.screenshot(),
      readFileSync(join(shots, "overview-" + width + ".png")),
      "theme round trip " + width,
    );
  }
  await page.getByLabel("Search executions").fill("no matches");
  await page.getByText("No matching executions", { exact: false }).waitFor();
  await capture("empty-320");
  await click("Reset filters");
  await page.locator(".item").last().focus();
  await page.keyboard.press("Enter");
  await page.locator(".trace li").first().waitFor();
  await capture("trace-320");
  await page.setViewportSize({ width: 390, height: 844 });
  await capture("trace-390");
  assert(
    await page
      .locator("dt")
      .first()
      .evaluate((el) => el.offsetWidth > 80),
  );

  await click("Logs");
  await capture("logs-390");
  await page.setViewportSize({ width: 1440, height: 900 });
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "Audit trail" })
    .click();
  await capture("audit-1440");
  const [download] = await Promise.all([
    page.waitForEvent("download", { timeout: 130000 }),
    click("Download audit"),
  ]);
  const bytes = readFileSync(await download.path());
  const data = JSON.parse(bytes);
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const sig = sign(
    null,
    Buffer.concat([Buffer.from("fastgentic.audit.v1\0"), bytes]),
    privateKey,
  );
  const key = Buffer.from(publicKey.export({ format: "jwk" }).x, "base64url");
  const expected = {
    execution: data.events[0].entry.execution,
    head: data.head,
  };
  assert(await verifyAuditCheckpoint(bytes, sig, key, expected));
  bytes[15] ^= 1;
  assert(!(await verifyAuditCheckpoint(bytes, sig, key, expected)));
  assert.equal(data.events.at(-1).checksum, data.head);
  assert.equal(
    data.events.filter((e) => e.entry.decision === "event-delivered").length,
    1,
  );
  assert(!JSON.stringify(data).includes("sensitive-"));
  await page.keyboard.press("Escape");
  await click("Runtime");
  await capture("runtime-1440");
  assert.deepEqual(issues, []);
} finally {
  await browser?.close();
  await server.close();
}
