import assert from "node:assert/strict";
import { mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { withGateway } from "./browser-session.mjs";
if (!process.argv[2]) throw Error("Supply a private coordinator workspace");
const work = resolve(process.argv[2]),
  shots = join(work, "screenshots");
mkdirSync(shots, { recursive: true });
await withGateway(work, "coordinator", async (url, browser) => {
  for (const width of [390, 768, 1280]) {
    const page = await browser.newPage({ viewport: { width, height: 844 } });
    try {
      await page.goto(url);
      await page.keyboard.press("Tab");
      assert.equal(
        await page.locator(":focus").innerText(),
        "Skip to case workspace",
      );
      await page
        .getByLabel("Role credential")
        .fill(readFileSync(join(work, "credentials/buyer"), "utf8"));
      await page.getByRole("button", { name: "Open workspace" }).click();
      const image = page.getByRole("img", {
        name: "Illustration of the fictional Willow Avenue house and garden",
      });
      await image.waitFor();
      assert.ok(
        await image.evaluate(async (img) => {
          await img.decode();
          return (
            img.naturalWidth > 0 &&
            img.src.startsWith("data:image/jpeg;base64,")
          );
        }),
      );
      const checks = await page.evaluate(() => {
        const luminance = (color) =>
          color
            .match(/[\d.]+/g)
            .slice(0, 3)
            .map(Number)
            .map((n) => {
              const v = n / 255;
              return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
            })
            .reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);
        const contrast = (el) => {
          let ancestor = el,
            background;
          do {
            background = getComputedStyle(ancestor).backgroundColor;
            ancestor = ancestor.parentElement;
          } while (background === "rgba(0, 0, 0, 0)" && ancestor);
          const a = luminance(getComputedStyle(el).color),
            b = luminance(background);
          return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
        };
        return {
          overflow: document.documentElement.scrollWidth > innerWidth,
          title: contrast(document.querySelector("h1")),
          action: contrast(document.querySelector(".controls button")),
        };
      });
      assert.equal(checks.overflow, false);
      assert.ok(checks.title >= 4.5 && checks.action >= 4.5);
      console.log(width + "px", checks);
      await page.screenshot({
        path: join(shots, "property-" + width + ".png"),
      });
    } finally {
      await page.close();
    }
  }
});
