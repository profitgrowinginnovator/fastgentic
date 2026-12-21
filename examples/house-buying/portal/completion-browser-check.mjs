import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { withGateway, refreshCase } from "./browser-session.mjs";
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
    await refreshCase(page);
    await page.getByLabel(label, { exact: true }).fill(value);
    await page.getByRole("button", { name: button, exact: true }).click();
    if (accepted) {
      const receipt = await page
        .getByText(status + " recorded · ", { exact: false })
        .textContent();
      const prefix = status + " recorded · ";
      assert.ok(receipt?.startsWith(prefix));
      assert.match(receipt.slice(prefix.length), /^(?:local|resident)-[0-9]+-[0-9]+$/);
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

export async function paymentSafetyAction(
  work,
  actor,
  reference,
  verification,
  shots,
) {
  await withGateway(work, "coordinator", async (url, browser) => {
    const page = await (await browser.newContext()).newPage();
    page.setDefaultTimeout(150000);
    await page.goto(url);
    await page
      .getByLabel("Role credential")
      .fill(readFileSync(join(work, "credentials", actor), "utf8"));
    await page.getByRole("button", { name: "Open workspace" }).click();
    await refreshCase(page);
    await page
      .getByLabel("Suspicious change reference", { exact: true })
      .fill(reference);
    if (verification)
      await page
        .getByLabel("Independent callback reference", { exact: true })
        .fill(verification);
    await page
      .getByRole("button", {
        name: verification ? "Verify payment change" : "Freeze completion",
        exact: true,
      })
      .click();
    await page
      .getByText(
        new RegExp(
          "^" +
            (verification ? "Independent verification" : "Payment hold") +
            " recorded · (?:local|resident)-[0-9]+-[0-9]+$",
        ),
      )
      .waitFor();
    await page.screenshot({ path: join(shots, actor + "-payment-safety.png") });
  });
}
