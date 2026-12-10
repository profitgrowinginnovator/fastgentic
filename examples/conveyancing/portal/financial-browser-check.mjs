import assert from "node:assert/strict";
import { mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { withGateway } from "./browser-session.mjs";

if (!process.argv[2]) throw Error("Supply the prepared funding workspace");
const work = resolve(process.argv[2]);
await withGateway(work, "buyerfunding", async (url, browser) => {
  const page = await browser.newPage();
  page.setDefaultTimeout(90000);
  await page.goto(url);
  await page
    .getByLabel("Role credential")
    .fill(readFileSync(join(work, "credentials/buyer"), "utf8"));
  await page.getByRole("button", { name: "Open workspace" }).click();
  await page.getByRole("button", { name: "Read accepted offer" }).click();
  const region = page.getByRole("region", {
    name: "Funding breakdown",
    exact: true,
  });
  await region.waitFor();
  assert.equal(
    await region
      .locator("dt")
      .allTextContents()
      .then((labels) => labels.join("|")),
    "Price|Allocated funding|Amount still to allocate",
  );
  const amounts = await region.locator("dd").allTextContents();
  assert.equal(amounts[0], "£625,000.00");
  assert.match(await page.locator("code").innerText(), /^local-/);
  const upload = page.getByLabel("Fictional gift declaration");
  const submit = page.getByRole("button", { name: "Submit gift evidence" });
  for (const [name, bytes] of [
    ["wrong.txt", 1],
    ["empty.md", 0],
    ["large.md", 2049],
  ]) {
    await upload.setInputFiles({
      name,
      mimeType: "text/plain",
      buffer: Buffer.alloc(bytes),
    });
    await page.getByRole("alert").filter({ hasText: "2048 bytes" }).waitFor();
    assert.equal(await submit.isDisabled(), true);
  }
  await upload.setInputFiles({
    name: "declaration.md",
    mimeType: "text/plain",
    buffer: Buffer.from("test selection"),
  });
  assert.equal(await submit.isEnabled(), true);
  console.log(
    "File selection rejected empty, oversized and disallowed extension; accepted bounded markdown.",
  );
  mkdirSync(join(work, "screenshots"), { recursive: true });
  await page.screenshot({
    path: join(work, "screenshots/funding-breakdown.png"),
  });
  console.log(
    "Signed accepted revision",
    amounts.join(" / "),
    await page.locator("code").innerText(),
  );
});
