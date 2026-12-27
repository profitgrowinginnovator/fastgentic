import { finishBrowserCheck } from "../../scripts/demos/webchat-exit.mjs";
import { offeredAction } from "./house-actions.mjs";
// Continue an isolated factory session after both real browser deliveries.
// Only signed presentation actions can change the sale. Never retry a mutation.
import assert from "node:assert/strict";
import { readFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { chromium } from "playwright";
const [root, out, mode, endpoint] = process.argv.slice(2);
const prepared = mode === "prepared";
const url = prepared
  ? endpoint
  : readFileSync(join(root, "url"), "utf8").trim();
assert.equal(new URL(url).hostname, "127.0.0.1");
mkdirSync(out, { recursive: true });
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
});
const legal = "buyer_conveyancer",
  audits = {};
const steps = [
  ["seller_conveyancer", "Answer evidence enquiry", "Evidence response sent"],
  [legal, "Approve evidence response", "Evidence approved"],
  ["buyer", "Agree date and authorise exchange", "Exchange authorised"],
  ["seller", "Agree date and authorise exchange", "Exchange authorised"],
  [legal, "Exchange contracts", "Contracts exchanged"],
  [legal, "Verify simulated completion", "Simulated funds confirmed"],
  [legal, "Complete sale", "Sale completed"],
  ["estate_agent", "Record key release", "Keys released"],
  [legal, "Record simulated registration", "Simulated registration recorded"],
];
try {
  for (const [index, [role, label, result]] of steps.entries()) {
    const mobile = ["buyer", "seller"].includes(role);
    const context = await browser.newContext({
      viewport: mobile
        ? { width: 390, height: 844 }
        : { width: 1440, height: 960 },
      colorScheme: index % 2 ? "dark" : "light",
    });
    const page = await context.newPage();
    const button = (name) => page.getByRole("button", { name, exact: true });
    const name = "sale-" + index + "-" + role;
    page.setDefaultTimeout(90000);
    try {
      await page.goto(url);
      await page
        .getByLabel("Invite code", { exact: true })
        .fill(
          readFileSync(
            join(
              root,
              prepared
                ? "credentials/website"
                : "session/workspace/invitations",
              role,
            ),
            "utf8",
          ).trim(),
        );
      await button("Open workspace").click();
      await page.getByText("Case overview", { exact: true }).waitFor();
      await page.waitForLoadState("networkidle");
      if (!mobile)
        await page
          .getByRole("complementary", { name: "Assigned matters" })
          .getByRole("button", { name: /18 Willow Avenue/ })
          .click();
      const task = await offeredAction(page, "Review · " + label);
      await task.click({ timeout: 30000 });
      await button(label).waitFor();
      if (mobile)
        await page
          .getByText(/£625,000.00 · Completion 2027-/)
          .first()
          .waitFor();
      await page.screenshot({ path: join(out, name + ".png"), fullPage: true });
      if (process.env.AXE_SCRIPT) {
        await page.evaluate(readFileSync(process.env.AXE_SCRIPT, "utf8"));
        audits[name] = await page.evaluate(async () =>
          (
            await window.axe.run(document, {
              runOnly: {
                type: "tag",
                values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"],
              },
            })
          ).violations.map((v) => v.id),
        );
        writeFileSync(
          join(out, "clearance-a11y.json"),
          JSON.stringify(audits, null, 2),
        );
      }
      const response = page.waitForResponse(
        (r) => new URL(r.url()).pathname === "/presentation-action",
      );
      await button(label).click();
      assert.equal((await response).status(), 200);
      await page.getByText(result, { exact: true }).first().waitFor();
      console.log(role, result);
      await button("Back to case").click();
      await page.getByText("Case overview", { exact: true }).waitFor();
      await page.waitForLoadState("networkidle");
      assert.equal(await task.count(), 0);
      if (index === steps.length - 1) {
        await page
          .getByText("Simulated registration has been recorded.", {
            exact: true,
          })
          .first()
          .waitFor();
        await page.screenshot({
          path: join(out, "registered.png"),
          fullPage: true,
        });
      }
    } catch (error) {
      console.error(name, (await page.locator("body").innerText()).slice(-460));
      throw error;
    } finally {
      await context.close();
    }
  }
  assert.deepEqual(Object.values(audits).flat(), []);
} finally {
  await browser.close();
}

finishBrowserCheck();
