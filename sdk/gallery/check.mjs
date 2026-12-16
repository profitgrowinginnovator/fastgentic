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
    const pages = page.getByRole("navigation", { name: "Paged requests page controls" });
    await page.getByRole("cell", { name: "Request Alpha" }).waitFor();
    await pages.getByRole("button", { name: "Next page" }).click();
    await page.getByRole("cell", { name: "Request Bravo" }).waitFor();
    await pages.getByRole("button", { name: "Previous page" }).click();
    await page.getByRole("cell", { name: "Request Alpha" }).waitFor();
    await page.getByRole("table", { name: "Conversation history" }).getByText("sample-thread").waitFor();
    for (const title of [
      "Request policy", "Delivery date comparison", "Review document versions", "Request progress",
      "Delivery risk", "Review execution graph", "Review trace", "Release metadata",
      "Protocol activity", "Review service metrics",
    ]) {
      await page.getByRole("region", { name: title, exact: true }).waitFor();
    }
    assert.equal(await page.locator("[aria-current=step]").innerText(), "Review\nCurrent");
    const executions = page.getByRole("region", { name: "Review execution graph" });
    await executions.getByLabel("Search executions").fill("unrelated");
    await executions.getByText("No matching executions.", { exact: true }).waitFor();
    await executions.getByLabel("Search executions").fill("");
    await executions.getByRole("cell", { name: "sample-review", exact: true }).waitFor();
    assert.match(await page.locator("figure").ariaSnapshot(), /In review/);
    assert.equal(await page.getByRole("alert").count(), 1);
    await page.getByText("Review guidance", { exact: true }).click();
    await page.getByText(/^Review the evidence before deciding\./).waitFor();
    await page.getByRole("button", { name: "Try fixture approval" }).click();
    assert.equal(await page.getByText("Fixture action received.", { exact: true }).count(), 0);
    const acknowledgement = page.getByRole("checkbox", { name: "I reviewed the fixture" });
    await acknowledgement.check();
    const sourcePanel = page.locator("#definition");
    await sourcePanel.locator("summary").click();
    await page.getByRole("button", { name: "Reissue fixture action" }).click();
    await sourcePanel.locator("summary").click();
    assert.equal(await acknowledgement.isChecked(), false);
    await acknowledgement.check();
    await page.getByRole("button", { name: "Try fixture approval" }).click();
    await page.getByText("Fixture action received.", { exact: true }).waitFor();
    for (const theme of ["light", "dark"]) {
      await page.getByLabel("Appearance").selectOption(theme);
      assert.equal(await page.locator("main").getAttribute("data-theme"), theme);
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
      const contrast = await page.locator(".fg-presentation").evaluateAll((surfaces) => {
        function luminance(color) {
          const channels = color.match(/\d+\.?\d*/g).slice(0, 3).map((channel) => {
            const value = Number(channel) / 255;
            return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
          });
          return channels[0] * 0.2126 + channels[1] * 0.7152 + channels[2] * 0.0722;
        }
        function backgroundOf(element) {
          while (element) {
            const color = getComputedStyle(element).backgroundColor;
            if (color !== "rgba(0, 0, 0, 0)" && color !== "transparent") return color;
            element = element.parentElement;
          }
          return "rgb(255, 255, 255)";
        }
        return surfaces.flatMap((surface) => {
          const samples = [surface, ...surface.querySelectorAll(
            ".fg-badge, .fg-metric p, .fg-feedback strong, .fg-feedback p, button:not(:disabled)",
          )];
          return samples.map((sample) => {
            const values = [luminance(getComputedStyle(sample).color), luminance(backgroundOf(sample))];
            return (Math.max(...values) + 0.05) / (Math.min(...values) + 0.05);
          });
        });
      });
      assert.ok(contrast.every((ratio) => ratio >= 4.5), `text contrast at ${width} in ${theme}`);
      await page.screenshot({ path: resolve(screenshots, `${width}-${theme}.png`), fullPage: true });
    }
    await page.getByRole("checkbox", { name: "I intend to sign this sample document" }).check();
    await page.getByRole("button", { name: "Sign sample document" }).click();
    const receipt = page.getByRole("textbox", { name: "Signature receipt" });
    await receipt.waitFor();
    const originalReceipt = await receipt.inputValue();
    const verifyReceipt = page.getByRole("button", { name: "Verify receipt" });
    await verifyReceipt.click();
    await page.getByText(/^Signature verified for the sample document/).waitFor();
    const tamperedReceipt = JSON.parse(originalReceipt);
    const firstByte = tamperedReceipt.signature[0];
    tamperedReceipt.signature = (firstByte === "A" ? "B" : "A") + tamperedReceipt.signature.slice(1);
    await receipt.fill(JSON.stringify(tamperedReceipt));
    await verifyReceipt.click();
    await page.getByText("Receipt verification failed.", { exact: true }).waitFor();
    tamperedReceipt.digest = "0".repeat(64);
    await receipt.fill(JSON.stringify(tamperedReceipt));
    await verifyReceipt.click();
    await page.getByText("Receipt verification failed.", { exact: true }).waitFor();
    await receipt.fill(originalReceipt);
    await verifyReceipt.click();
    await page.getByText(/^Signature verified for the sample document/).waitFor();
    await page.getByText("Try the JSON definition", { exact: true }).click();
    const editor = page.getByRole("textbox", { name: "Presentation JSON" });
    const draft = JSON.parse(await editor.inputValue());
    draft.elements.heading.props.text = "Edited workspace";
    await editor.fill(JSON.stringify(draft));
    await page.getByRole("button", { name: "Apply JSON" }).click();
    await page.getByRole("heading", { name: "Edited workspace" }).waitFor();
    draft.elements.policy.props.source = "risk";
    await editor.fill(JSON.stringify(draft));
    await page.getByRole("button", { name: "Apply JSON" }).click();
    await page.getByText("Request policy unavailable.", { exact: true }).waitFor();
    draft.elements.policy.props.source = "https://example.invalid/file";
    await editor.fill(JSON.stringify(draft));
    await page.getByRole("button", { name: "Apply JSON" }).click();
    await page.getByText("This JSON is outside the supported catalogue.").waitFor();
    draft.elements.policy.props.source = "policy";
    draft.elements.heading.type = "Script";
    await editor.fill(JSON.stringify(draft));
    await page.getByRole("button", { name: "Apply JSON" }).click();
    await page.getByText("This JSON is outside the supported catalogue.").waitFor();
    await page.getByRole("heading", { name: "Edited workspace" }).waitFor();
    assert.deepEqual(errors, []);
    await page.close();
    console.log(`Gallery passed at ${width}×${height} in light and dark`);
  }
} finally {
  await browser.close();
}
