import assert from "node:assert/strict";
import { mkdir } from "node:fs/promises";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright";

const directory = resolve(process.argv[2] ?? "../target/catalogue-gallery");
const screenshots = resolve(process.argv[3] ?? directory, "screenshots");
await mkdir(screenshots, { recursive: true });
const browser = await chromium.launch({
  executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE || undefined,
});
try {
  for (const [width, height] of [[1440, 900], [1024, 768], [390, 844], [320, 844]]) {
    const page = await browser.newPage({ viewport: { width, height } });
    const errors = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await page.goto(pathToFileURL(resolve(directory, "index.html")).href);
    await page.getByRole("heading", { name: "Catalogue gallery" }).waitFor();
    await page.keyboard.press("Tab");
    assert.equal(await page.getByLabel("Appearance").evaluate(select => select.matches(":focus-visible")), true);
    await page.getByRole("table", { name: "Review checklist" }).waitFor();
    assert.match(await page.locator("figure").ariaSnapshot(), /In review/);
    assert.equal(await page.getByRole("alert").count(), 1);
    await page.getByText("Review guidance", { exact: true }).click();
    await page.getByText("Review the evidence before deciding.", { exact: true }).waitFor();
    await page.getByRole("button", { name: "Try fixture approval" }).click();
    assert.equal(await page.getByText("Fixture action received.", { exact: true }).count(), 0);
    const acknowledgement = page.getByRole("checkbox", { name: "I reviewed the fixture" });
    await acknowledgement.check();
    await page.getByRole("button", { name: "Reissue fixture action" }).click();
    assert.equal(await acknowledgement.isChecked(), false);
    await acknowledgement.check();
    await page.getByRole("button", { name: "Try fixture approval" }).click();
    await page.getByText("Fixture action received.", { exact: true }).waitFor();
    for (const theme of ["light", "dark"]) {
      await page.getByLabel("Appearance").selectOption(theme);
      assert.equal(await page.locator("main").getAttribute("data-theme"), theme);
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
      await page.screenshot({ path: resolve(screenshots, `${width}-${theme}.png`), fullPage: true });
    }
    assert.deepEqual(errors, []);
    await page.close();
    console.log(`Gallery passed at ${width}×${height} in light and dark`);
  }
} finally {
  await browser.close();
}
