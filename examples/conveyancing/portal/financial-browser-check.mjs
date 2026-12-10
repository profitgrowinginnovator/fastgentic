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
    "Price|Confirmed funds|Still to confirm",
  );
  const amounts = await region.locator("dd").allTextContents();
  assert.equal(amounts[0], "£625,000.00");
  assert.match(await page.locator("code").innerText(), /^local-/);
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
