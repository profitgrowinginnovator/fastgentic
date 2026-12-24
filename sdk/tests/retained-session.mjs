// Test-only browser for the signed package upgrade race. The native test
// owns both installed services and the private synthetic workspace.
import { chromium } from "playwright";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";

const [session, port, stage] = process.argv.slice(2);
assert(["start", "resume"].includes(stage));
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
});
try {
  for (const actor of ["alex_morgan", "mina_lee"]) {
    const page = await browser.newPage();
    page.setDefaultTimeout(120000);
    const button = (name) => page.getByRole("button", { name, exact: true });
    await page.goto("http://127.0.0.1:" + port);
    await page
      .getByLabel("Invite code", { exact: true })
      .fill(
        readFileSync(
          join(session, "credentials/website", actor),
          "utf8",
        ).trim(),
      );
    await button("Open workspace").click();
    await button("Actions for Northbank Print").click();
    const initial = button("Release to payment queue");
    const pending = button("Schedule for 29 Dec");
    if (actor === "mina_lee") {
      await initial.waitFor();
      assert.equal(await pending.count(), 0);
    } else {
      if (stage === "start") {
        await initial.waitFor();
        await page.getByRole("checkbox").check();
        await initial.click();
      }
      await pending.waitFor();
      assert.equal(await initial.count(), 0);
    }
    await page.close();
  }
  console.log("Private pending invoice verified on " + stage);
} finally {
  await browser.close();
}
