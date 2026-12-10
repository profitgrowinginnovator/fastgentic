import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { withGateway } from "./browser-session.mjs";
export async function completionAction(
  work,
  actor,
  label,
  value,
  button,
  status,
  shots,
  accepted = true,
) {
  await withGateway(work, "coordinator", async (url, browser) => {
    const page = await (await browser.newContext()).newPage();
    page.setDefaultTimeout(90000);
    await page.goto(url);
    await page
      .getByLabel("Role credential")
      .fill(readFileSync(join(work, "credentials", actor), "utf8"));
    await page.getByRole("button", { name: "Open workspace" }).click();
    await page.getByRole("button", { name: "Refresh case" }).click();
    await page.getByLabel(label, { exact: true }).fill(value);
    await page.getByRole("button", { name: button, exact: true }).click();
    if (accepted) {
      const receipt = await page
        .getByText(new RegExp("^" + status + " recorded · local-"))
        .textContent();
      assert.ok(receipt);
      console.log(receipt);
      await page.screenshot({ path: join(shots, actor + "-completion.png") });
    } else {
      await page
        .getByRole("alert")
        .filter({ hasText: /signed coordinator/ })
        .waitFor();
    }
  });
}
