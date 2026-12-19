// Browser acceptance against an isolated running signed workspace.
import assert from "node:assert/strict";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { chromium } from "playwright";
const [root, out, axe] = process.argv.slice(2);
const url = readFileSync(join(root, "url"), "utf8").trim();
assert.equal(new URL(url).hostname, "127.0.0.1");
const invitations = JSON.parse(
  readFileSync(join(root, "project/test-invitations.json")),
);
mkdirSync(out, { recursive: true });
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
});
const errors = [],
  reports = [];
try {
  for (const role of [
    "buyer",
    "seller",
    "buyer_conveyancer",
    "seller_conveyancer",
    "estate_agent",
  ]) {
    const context = await browser.newContext({
      colorScheme: "light",
      viewport: { width: 1440, height: 900 },
    });
    const page = await context.newPage();
    page.on("pageerror", (e) => errors.push(e.message));
    page.setDefaultTimeout(200000);
    await page.goto(url);
    const upload = page.getByLabel("Invitation file", { exact: true });
    if (role === "buyer") {
      await upload.setInputFiles({
        name: "invalid",
        mimeType: "text/plain",
        buffer: Buffer.alloc(67),
      });
      await page.getByRole("button", { name: "Open workspace" }).click();
      await page.getByRole("alert").waitFor();
    }
    await upload.setInputFiles({
      name: "invitation",
      mimeType: "text/plain",
      buffer: Buffer.from(invitations[role]),
    });
    await page.getByRole("button", { name: "Open workspace" }).click();
    const progress = page.getByRole("region", {
      name: "Sale progress",
      exact: true,
    });
    await progress.locator("[aria-current=step]").waitFor();
    assert.equal(await progress.getByRole("listitem").count(), 5);
    const queue = page.getByRole("complementary", { name: "Assigned matters" });
    if (role.includes("conveyancer")) {
      assert.equal(await queue.getByRole("listitem").count(), 25);
      await queue.getByRole("button", { name: "Next", exact: true }).click();
      await queue.getByRole("button", { name: /CASE-30/ }).waitFor();
      await queue.getByRole("listitem").nth(5).waitFor({ state: "detached" });
      assert.equal(await queue.getByRole("listitem").count(), 5);
      await queue
        .getByRole("button", { name: "Previous", exact: true })
        .click();
      await queue.getByRole("button", { name: /18 Willow Avenue/ }).click();
      await progress.locator("[aria-current=step]").waitFor();
    } else if (role === "buyer" || role === "seller") {
      assert.equal(await queue.count(), 0);
    }
    await page.addScriptTag({ content: readFileSync(axe, "utf8") });
    for (const mode of ["light", "dark"]) {
      if (mode === "dark")
        await page.getByRole("button", { name: "Switch to dark mode" }).click();
      for (const [width, height] of [
        [1440, 900],
        [1024, 768],
        [390, 844],
        [320, 700],
      ]) {
        await page.setViewportSize({ width, height });
        await page.evaluate(() => document.fonts.ready);
        await page.waitForTimeout(250);
        const name = [role, mode, width].join("-");
        await page.screenshot({
          path: join(out, name + ".png"),
          animations: "disabled",
        });
        const report = await page.evaluate(async () => {
          const result = await window.axe.run();
          return {
            overflow: document.documentElement.scrollWidth > innerWidth,
            findings: result.violations.map((v) => ({
              id: v.id,
              impact: v.impact,
              nodes: v.nodes.map((n) => [n.target, n.failureSummary]),
            })),
          };
        });
        reports.push({ name, ...report });
        writeFileSync(
          join(out, "audit.json"),
          JSON.stringify(reports, null, 2),
        );
        console.log(
          name,
          report.overflow,
          report.findings.map((v) => v.id),
        );
      }
      await page.setViewportSize({ width: 1440, height: 900 });
    }
    await context.close();
  }
  assert.deepEqual(errors, []);
  assert.deepEqual(
    reports
      .filter(
        (r) =>
          r.overflow ||
          r.findings.some((f) => ["serious", "critical"].includes(f.impact)),
      )
      .map((r) => r.name),
    [],
  );
} finally {
  await browser.close();
}
