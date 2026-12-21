import { chromium } from "playwright";
import { readFileSync } from "node:fs";
import { randomUUID } from "node:crypto";
const { uri, code } = JSON.parse(readFileSync(0, "utf8"));
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
});
try {
  const page = await browser.newPage();
  page.setDefaultTimeout(7000);
  await page.route("**/*", (r) =>
    new URL(r.request().url()).origin === new URL(uri).origin
      ? r.continue()
      : r.abort(),
  );
  await page.goto(uri);
  await page.locator("input[name=user_code]").fill(code);
  const go = () => page.getByRole("button", { name: "Continue" }).click();
  await go();
  await go();
  await page.locator("input[name=login]").fill("synthetic");
  await page.locator("input[name=password]").fill(randomUUID());
  await page.locator("button[type=submit]").click();
  await go();
  await page.waitForLoadState("networkidle");
} catch {
  console.error("Device flow interaction failed");
  process.exitCode = 1;
} finally {
  await browser.close();
}
