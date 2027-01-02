// Local evidence only. Capture authenticated synthetic sessions before any
// workflow action. Never save invitation pages, HTTP traffic or browser state.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

export async function captureHomes(tabs, directory, mode) {
  const out = join(directory, mode);
  mkdirSync(out, { mode: 0o700 });
  const report = [];
  for (const [role, page] of Object.entries(tabs)) {
    const original = page.viewportSize();
    const switchTo = async (theme) => {
      const toggle = page.getByRole("button", {
        name: "Switch to " + theme + " mode",
        exact: true,
      });
      if (await toggle.count()) await toggle.click();
      await page
        .getByRole("button", {
          name: "Switch to " + (theme === "light" ? "dark" : "light") + " mode",
          exact: true,
        })
        .waitFor();
    };
    await page.bringToFront();
    await page.addScriptTag({
      path: fileURLToPath(
        new URL("../node_modules/axe-core/axe.min.js", import.meta.url),
      ),
    });
    const initial = (await page
      .getByRole("button", { name: "Switch to dark mode" })
      .count())
      ? "light"
      : "dark";
    try {
      for (const [width, height] of [
        [1440, 990],
        [390, 844],
      ]) {
        await page.setViewportSize({ width, height });
        for (const theme of ["light", "dark"]) {
          await switchTo(theme);
          await page.getByText("Case overview", { exact: true }).waitFor();
          assert.equal(
            await page.getByLabel("Invite code", { exact: true }).count(),
            0,
          );
          const result = await page.evaluate(async () => {
            await document.fonts.ready;
            window.scrollTo(0, 0);
            const audit = await window.axe.run(document, {
              runOnly: {
                type: "tag",
                values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"],
              },
            });
            return {
              overflow: document.documentElement.scrollWidth - innerWidth,
              violations: audit.violations.map((v) => v.id),
              axe: window.axe.version,
            };
          });
          const file = role + "-" + width + "-" + theme + ".png";
          const bytes = await page.screenshot({
            path: join(out, file),
            fullPage: true,
            animations: "disabled",
          });
          report.push({
            file,
            ...result,
            sha256: createHash("sha256").update(bytes).digest("hex"),
          });
        }
      }
    } finally {
      await switchTo(initial);
      if (original) await page.setViewportSize(original);
      await page.evaluate(() => window.scrollTo(0, 0));
    }
  }
  writeFileSync(
    join(out, "audit.json"),
    JSON.stringify(report, null, 2) + "\n",
    { flag: "wx", mode: 0o600 },
  );
  assert.equal(report.length, 20);
  assert.deepEqual(
    report.filter((r) => r.overflow > 1 || r.violations.length),
    [],
  );
  console.log(
    "Verified five participant homes in both themes at phone and desktop widths",
    mode,
  );
}
