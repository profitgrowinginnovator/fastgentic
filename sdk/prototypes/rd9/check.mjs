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
  await desktop.getByRole("heading", { name: "Supplier onboarding", exact: true }).waitFor();
  const transcript = await desktop.getByRole("region", { name: "Conversation messages" }).boundingBox();
  const composer = await desktop.getByRole("form", { name: "Message composer" }).boundingBox();
  assert.ok(transcript && composer && transcript.y + transcript.height < composer.y);
  const attachment = await desktop.getByRole("button", { name: "Attach file" }).boundingBox();
  const field = await desktop.getByRole("textbox", { name: "Message" }).boundingBox();
  const send = await desktop.getByRole("button", { name: "Send" }).boundingBox();
  assert.ok(attachment && field && send && attachment.x < field.x && field.x < send.x);
  await desktop.screenshot({ path: resolve(folder, "desktop-light.png") });
  await desktop.getByRole("textbox", { name: "Message" }).fill("Who should review the agreement?");
  await desktop.screenshot({ path: resolve(folder, "desktop-draft.png") });
  await desktop.getByRole("textbox", { name: "Message" }).fill("");
  await desktop.getByRole("button", { name: "Northstar supply agreement" }).click();
  await desktop.getByText(/Sample agreement/).waitFor();
  await desktop.getByRole("button", { name: "Mark agreement reviewed" }).click();
  await desktop.getByText("Review updated.", { exact: true }).waitFor();
  await desktop.getByText("Review complete", { exact: true }).waitFor();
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
  await desktop.getByText(/^The supply agreement is the remaining approval\./).waitFor();
  await desktop.getByText("review-note.txt", { exact: true }).waitFor();
  await desktop.getByLabel("Host").selectOption("1");
  await desktop.getByRole("heading", { name: "Incident handoff", exact: true }).waitFor();
  assert.equal(await desktop.getByText("Review updated.", { exact: true }).count(), 0);
  await desktop.getByRole("button", { name: "New conversation" }).click();
  await desktop.getByRole("heading", { name: "Start a conversation" }).waitFor();
  await desktop.getByRole("button", { name: "Incident handoff", exact: true }).click();
  await desktop.getByRole("button", { name: "Dark theme" }).click();
  await desktop.getByText("Compact", { exact: true }).click();
  await desktop.screenshot({ path: resolve(folder, "compact-dark.png") });
  assert.deepEqual(errors, []);

  for (const width of [390, 320]) {
    const mobile = await browser.newPage({ viewport: { width, height: 844 } });
    await mobile.goto(url);
    await mobile.getByRole("button", { name: "Dark theme" }).click();
    const details = mobile.getByRole("button", { name: "Details", exact: true });
    await details.click();
    await mobile.getByRole("heading", { name: "Active tasks" }).waitFor();
    await details.click();
    await mobile.getByRole("button", { name: "History", exact: true }).click();
    await mobile.getByRole("button", { name: "Monthly reviews" }).waitFor();
    await mobile.getByRole("button", { name: "History", exact: true }).click();
    assert.equal(await mobile.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
    await mobile.screenshot({ path: resolve(folder, `mobile-${width}-dark.png`), fullPage: true });
    await mobile.close();
  }
} finally {
  await browser.close();
}
console.log("RD-9 prototype interactions and responsive layouts passed");
