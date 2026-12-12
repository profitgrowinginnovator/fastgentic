import assert from "node:assert/strict";
import { mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { withGateway } from "./browser-session.mjs";
const work = process.argv[2] && resolve(process.argv[2]);
if (!work) throw Error("Supply the prepared estate directory");
mkdirSync(join(work, "screenshots"), { recursive: true });
await withGateway(work, "estatefirm", async (url, browser) => {
  const page = await (
    await browser.newContext({ viewport: { width: 1280, height: 800 } })
  ).newPage();
  page.setDefaultTimeout(45000);
  await page.goto(url);
  await page
    .getByLabel("Role credential")
    .fill(readFileSync(join(work, "credentials", "estate_agent"), "utf8"));
  const button = (name) => page.getByRole("button", { name, exact: true });
  await button("Open workspace").click();
  await button("Search portfolio").click();
  await page
    .getByRole("cell", { name: "18 Willow Avenue", exact: true })
    .waitFor();
  await button("Next listings").click();
  await page
    .getByRole("cell", { name: "2 Rowan Close", exact: true })
    .waitFor();
  assert.equal(
    await page
      .getByRole("cell", { name: "18 Willow Avenue", exact: true })
      .count(),
    0,
  );
  await page.getByLabel("Listing stage").selectOption("listed");
  await page.getByLabel("Sort listings").selectOption("price_asc");
  await button("Search portfolio").click();
  await page.getByText("2 matching listings", { exact: true }).waitFor();
  assert.match(
    await page.locator("tbody tr").first().innerText(),
    /11 Larch Mews/,
  );
  assert.equal(await button("Next listings").isDisabled(), true);
  await page.screenshot({
    path: join(work, "screenshots", "estate-portfolio.png"),
  });
  await page.getByLabel("Find a property").fill("no such synthetic listing");
  await button("Search portfolio").click();
  await page.getByText("No matching records.", { exact: true }).waitFor();
});
const db = new DatabaseSync(join(work, "estatefirm/state/executions.sqlite"), {
  readOnly: true,
});
try {
  const rows = db
    .prepare(
      "SELECT json_extract(record,'$.route') route,count(*) n FROM executions WHERE json_extract(record,'$.status')='completed' GROUP BY route",
    )
    .all();
  assert.ok(rows.some((r) => r.route === "browse_sales" && r.n >= 4));
  assert.ok(rows.some((r) => r.route === "record_listing" && r.n === 4));
  console.log("Signed portfolio reads and listing intakes", rows);
} finally {
  db.close();
}
