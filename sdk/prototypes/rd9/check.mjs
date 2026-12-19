import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright";

const folder = resolve(process.argv[2] ?? "../target/rd9-prototype");
const url = pathToFileURL(resolve(folder, "index.html")).href;
const browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE });
try {
  const desktop = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  const errors = [];
  desktop.on("pageerror", error => errors.push(error.message));
  await desktop.goto(url);
  await desktop.getByRole("heading", { name: "Invoice review", exact: true }).waitFor();
  const transcript = await desktop.getByRole("region", { name: "Conversation messages" }).boundingBox();
  const composer = await desktop.getByRole("form", { name: "Message composer" }).boundingBox();
  assert.ok(transcript && composer && transcript.y + transcript.height < composer.y);
  const attachment = await desktop.getByRole("button", { name: "Attach file" }).boundingBox();
  const field = await desktop.getByRole("textbox", { name: "Message" }).boundingBox();
  const send = await desktop.getByRole("button", { name: "Send" }).boundingBox();
  assert.ok(attachment && field && send && attachment.x < field.x && field.x < send.x);
  await desktop.screenshot({ path: resolve(folder, "desktop-light.png") });
  await desktop.getByRole("textbox", { name: "Message" }).fill("Does the invoice match the purchase order?");
  await desktop.screenshot({ path: resolve(folder, "desktop-draft.png") });
  await desktop.getByRole("textbox", { name: "Message" }).fill("");
  await desktop.getByRole("button", { name: "Purchase order PO-2081" }).click();
  await desktop.getByText(/Sample purchase order/).waitFor();
  await desktop.getByRole("table", { name: "Invoice line items" }).getByRole("cell", { name: "Design workshop" }).waitFor();
  await desktop.getByText("£1,800.00", { exact: true }).waitFor();
  await desktop.getByText("Approval details", { exact: true }).click();
  assert.equal(await desktop.getByRole("textbox", { name: "Rejection reason" }).count(), 0);
  const approve = desktop.getByRole("button", { name: "Approve invoice", exact: true });
  assert.equal(await approve.getAttribute("data-emphasis"), "primary");
  await desktop.getByText("Reject invoice", { exact: true }).scrollIntoViewIfNeeded();
  await desktop.screenshot({ path: resolve(folder, "invoice-actions.png") });
  await approve.click();
  await desktop.getByText("Review updated.", { exact: true }).waitFor();
  await desktop.getByText("Approved", { exact: true }).waitFor();
  await desktop.getByText("No active tasks.", { exact: true }).waitFor();
  await desktop.locator('input[type="file"]').setInputFiles({
    name: "review-note.txt", mimeType: "text/plain", buffer: Buffer.from("Sample attachment"),
  });
  await desktop.getByRole("button", { name: "Remove file" }).waitFor();
  await desktop.getByRole("textbox", { name: "Message" }).fill("Can you remind me about the remaining approval?");
  await desktop.getByRole("button", { name: "Send" }).click();
  await desktop.getByRole("button", { name: "Stop reply" }).click();
  await desktop.getByRole("button", { name: "Simulate disconnect" }).click();
  await desktop.getByRole("button", { name: "Continue reply" }).click();
  await desktop.getByRole("button", { name: "Reconnect", exact: true }).click();
  await desktop.getByText(/^The three line items total/).waitFor();
  await desktop.getByText("review-note.txt", { exact: true }).waitFor();
  await desktop.getByLabel("Host").selectOption("1");
  await desktop.getByRole("heading", { name: "Incident handoff", exact: true }).waitFor();
  await desktop.getByRole("heading", { name: "INC-1048 · Checkout timeouts" }).waitFor();
  await desktop.getByText("Recovery timeline", { exact: true }).click();
  await desktop.getByRole("region", { name: "Incident events (UTC)" }).getByText("10:54", { exact: true }).waitFor();
  assert.equal(await desktop.getByText("Review updated.", { exact: true }).count(), 0);
  await desktop.getByRole("button", { name: "New conversation" }).click();
  await desktop.getByRole("heading", { name: "Start a conversation" }).waitFor();
  await desktop.getByRole("button", { name: "Incident handoff", exact: true }).click();
  await desktop.getByRole("button", { name: "Dark theme" }).click();
  await desktop.getByText("Compact", { exact: true }).click();
  await desktop.screenshot({ path: resolve(folder, "compact-dark.png") });
  await desktop.getByText("Full page", { exact: true }).click();
  await desktop.getByLabel("Host").selectOption("0");
  await desktop.getByText("Approval details", { exact: true }).click();
  await desktop.getByText("Reject invoice", { exact: true }).click();
  const reason = desktop.getByRole("textbox", { name: "Rejection reason" });
  assert.equal(await reason.evaluate(element => element.validity.valueMissing), true);
  await reason.fill("The layout charges exceed PO-2081.");
  await desktop.getByRole("button", { name: "Submit rejection", exact: true }).scrollIntoViewIfNeeded();
  await desktop.screenshot({ path: resolve(folder, "invoice-reject-form.png") });
  await desktop.getByRole("button", { name: "Submit rejection", exact: true }).click();
  const decision = desktop.getByRole("region", { name: "Review status" });
  await decision.getByText("Rejected", { exact: true }).waitFor();
  await decision.getByText("The layout charges exceed PO-2081.", { exact: true }).waitFor();
  assert.deepEqual(errors, []);

  for (const width of [390, 320]) {
    const mobile = await browser.newPage({ viewport: { width, height: 844 } });
    await mobile.goto(url);
    await mobile.getByRole("button", { name: "Dark theme" }).click();
    await mobile.getByLabel("Host").selectOption("1");
    await mobile.getByRole("heading", { name: "INC-1048 · Checkout timeouts" }).waitFor();
    await mobile.getByText("0.2% · below the 1% alert threshold", { exact: true }).waitFor();
    const handoff = mobile.getByRole("region", { name: "Handoff", exact: true });
    const records = await handoff.locator("dl").boundingBox();
    const acknowledge = handoff.getByRole("button", { name: "Acknowledge handoff", exact: true });
    const action = await acknowledge.boundingBox();
    assert.ok(records && action && action.y - records.y - records.height >= 12);
    if (width === 390) {
      await acknowledge.scrollIntoViewIfNeeded();
      await mobile.screenshot({ path: resolve(folder, "mobile-handoff.png"), fullPage: true });
      await mobile.getByRole("region", { name: "Conversation messages" }).evaluate(element => { element.scrollTop = 0; });
    }
    const details = mobile.getByRole("button", { name: "Details", exact: true });
    await details.click();
    await mobile.getByRole("heading", { name: "Active tasks" }).waitFor();
    await details.click();
    await mobile.getByRole("button", { name: "History", exact: true }).click();
    await mobile.getByRole("button", { name: "Weekly service review" }).waitFor();
    await mobile.getByRole("button", { name: "History", exact: true }).click();
    assert.equal(await mobile.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
    await mobile.screenshot({ path: resolve(folder, `mobile-${width}-dark.png`), fullPage: true });
    await mobile.close();
  }
} finally {
  await browser.close();
}
console.log("RD-9 prototype interactions and responsive layouts passed");
