// Disposable provider browser driver. The test owns the callback and exchanges the code.
import { chromium } from "playwright";
import { readFileSync } from "node:fs";
const { url, password, callback } = JSON.parse(readFileSync(0, "utf8"));
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
});
try {
  const page = await browser.newPage({ ignoreHTTPSErrors: true });
  await page.route("**/*", (r) =>
    new URL(r.request().url()).origin === new URL(url).origin
      ? r.continue()
      : r.abort(),
  );
  page.setDefaultTimeout(10000);
  let complete;
  const result = new Promise((resolve) => {
    complete = resolve;
  });
  await page.route(callback + "?**", async (route) => {
    const response = new URL(route.request().url());
    await route.fulfill({
      status: 200,
      contentType: "text/plain",
      body: "Complete",
    });
    complete(Object.fromEntries(response.searchParams));
  });
  await page.goto(url);
  const email = page
    .locator("input[type=email],input[autocomplete=username],input[name=email]")
    .first();
  await email.fill("tester@example.test");
  const field = page.locator("input[type=password]").first();
  if (!(await field.isVisible())) await email.press("Enter");
  await field.fill(password);
  await field.press("Enter");
  for (let i = 0; i < 40; i++) {
    if (page.url().startsWith(callback + "?")) break;
    const grant = page
      .getByRole("button", {
        name: /^(allow|accept|authorize|consent|approve)$/i,
      })
      .first();
    if (await grant.isVisible()) await grant.click();
    await page.waitForTimeout(250);
  }
  if (!page.url().startsWith(callback + "?")) throw new Error();
  const response = await result;
  if (!response.code || !response.state) throw new Error();
  process.stdout.write(JSON.stringify(response));
} catch {
  const page = browser.contexts()[0]?.pages()[0];
  if (page)
    console.error(
      "Login did not finish",
      await page
        .locator("button")
        .allTextContents()
        .catch(() => []),
      await page
        .locator("input")
        .evaluateAll((inputs) => inputs.map((i) => i.type))
        .catch(() => []),
    );
  process.exitCode = 1;
} finally {
  await browser.close();
}
