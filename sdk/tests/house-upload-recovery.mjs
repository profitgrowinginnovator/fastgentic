// Disposable --portfolio factory only. Lose one successful upload response,
// then reconcile through the same user's authorised overview.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { chromium } from "playwright";
import { offeredAction } from "./house-actions.mjs";

const [root] = process.argv.slice(2);
const url = readFileSync(join(root, "url"), "utf8").trim();
assert.equal(new URL(url).hostname, "127.0.0.1");
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
});
try {
  const page = await browser.newPage();
  page.setDefaultTimeout(45000);
  const section = page.getByRole("region", { name: "Your actions" });
  const button = (name) => section.getByRole("button", { name, exact: true });
  await page.goto(url);
  await page
    .getByLabel("Invite code", { exact: true })
    .fill(
      readFileSync(
        join(root, "session/workspace/invitations/buyer"),
        "utf8",
      ).trim(),
    );
  await page.getByRole("button", { name: "Open workspace" }).click();
  const offer = await offeredAction(page, "Review revised offer");
  const picker = section.locator("input[type=file]");
  await picker.setInputFiles({
    name: "invalid.html",
    mimeType: "text/html",
    buffer: Buffer.from("test"),
  });
  assert(await button("Upload document").isDisabled());
  const file = "Buyer-contribution.pmd";
  await picker.setInputFiles(join(root, "samples", file));
  await section.getByText(file, { exact: true }).waitFor();
  assert(await offer.isDisabled());
  await page.evaluate(() =>
    document.dispatchEvent(new Event("visibilitychange")),
  );
  assert(await button("Refresh case").isDisabled());
  await button("Remove file").click();
  assert(await button("Upload document").isDisabled());
  await picker.setInputFiles(join(root, "samples", file));
  let sends = 0,
    accepted = false;
  await page.route("**/artifact-upload", async (route) => {
    sends++;
    if (sends === 1) accepted = (await route.fetch()).ok();
    await route.abort("connectionclosed");
  });
  await button("Upload document").click();
  await section.getByText(/could not be confirmed/).waitFor();
  assert(accepted);
  assert.equal(await button("Upload document").count(), 0);
  assert.equal(await picker.count(), 0);
  assert(await button("Refresh case").isEnabled());
  const read = page.waitForResponse(
    (r) => new URL(r.url()).pathname === "/invoke/matter_portfolio.detail",
  );
  await button("Refresh case").click();
  assert.equal((await read).status(), 200);
  await offeredAction(page, "Review revised offer");
  assert.equal(await button("Upload document").count(), 0);
  assert.equal(await section.getByRole("alert").count(), 0);
  assert.equal(sends, 1);
  console.log(
    "Lost receipt reconciled with one accepted submission and no replay",
  );

  const seller = await browser.newPage();
  seller.setDefaultTimeout(45000);
  await seller.goto(url);
  await seller
    .getByLabel("Invite code", { exact: true })
    .fill(
      readFileSync(
        join(root, "session/workspace/invitations/seller"),
        "utf8",
      ).trim(),
    );
  await seller.getByRole("button", { name: "Open workspace" }).click();
  const actions = seller.getByRole("region", { name: "Your actions" });
  await actions
    .locator("input[type=file]")
    .setInputFiles(join(root, "samples", "Seller-fixtures.pmd"));
  const receipt = seller.waitForResponse("**/artifact-upload");
  await actions.getByRole("button", { name: "Upload document" }).click();
  assert((await receipt).ok());
  await seller
    .getByRole("button", { name: /Memorandum of sale.*Revision 1/ })
    .click();
  const fresh = seller.waitForResponse("**/invoke/matter_portfolio.detail");
  await seller.getByRole("button", { name: "Back to case" }).click();
  assert((await fresh).ok());
  await actions.getByRole("button", { name: "Refresh case" }).waitFor();
  assert.equal(await actions.locator("input[type=file]").count(), 0);
  console.log(
    "Returning from a document rechecked the completed seller request",
  );
} finally {
  await browser.close();
}
