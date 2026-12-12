import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { withGateway } from "./browser-session.mjs";
export async function signInstruction(work, role, earliest, latest, key) {
  let signed;
  await withGateway(work, "coordinator", async (url, browser) => {
    const page = await (await browser.newContext()).newPage();
    page.setDefaultTimeout(60000);
    await page.goto(url);
    await page
      .getByLabel("Role credential")
      .fill(readFileSync(join(work, "credentials", role), "utf8"));
    await page.getByRole("button", { name: "Open workspace" }).click();
    await page.getByRole("button", { name: "Refresh case" }).click();
    await page.getByLabel("Earliest available case day").fill(String(earliest));
    await page.getByLabel("Latest available case day").fill(String(latest));
    await page
      .getByLabel("Client instruction key")
      .setInputFiles({
        name: role + ".pk8",
        mimeType: "application/octet-stream",
        buffer: key.export({ format: "der", type: "pkcs8" }),
      });
    await page
      .getByRole("button", { name: "Sign client instructions" })
      .click();
    const link = page.getByRole("link", {
      name: "Download signed instructions",
    });
    await link.waitFor();
    signed = await page.evaluate(
      async (href) => (await fetch(href)).json(),
      await link.getAttribute("href"),
    );
    assert.deepEqual(
      [signed.role, signed.earliest, signed.latest],
      [role, earliest, latest],
    );
  });
  return signed;
}
