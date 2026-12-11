import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { mkdirSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { circulateInBrowser } from "../conveyancing/portal/circulate-offer-browser.mjs";
import { withGateway } from "../conveyancing/portal/browser-session.mjs";
if (!process.argv[2])
  throw Error("Supply the estate workspace with an A2A-delivered proposal");
const estate = resolve(process.argv[2]);
const db = new DatabaseSync(join(estate, "estatefirm/sql/business.sqlite"), {
  readOnly: true,
});
try {
  const row = db
    .prepare(
      "SELECT revision,price_pence FROM proposal_receipt WHERE case_id=? ORDER BY revision DESC LIMIT 1",
    )
    .get("FG-CONV-001");
  assert.ok(row, "The estate firm must first receive a proposal over A2A");
  const price = new Intl.NumberFormat("en-GB", {
    style: "currency",
    currency: "GBP",
  }).format(row.price_pence / 100);
  await withGateway(estate, "estatefirm", async (url, browser) => {
    const page = await circulateInBrowser(
      estate,
      url,
      browser,
      "Revision " + row.revision + " · " + price,
    );
    mkdirSync(join(estate, "screenshots"), { recursive: true });
    await page.screenshot({
      path: join(estate, "screenshots/estate-circulation.png"),
    });
  });
  assert.equal(
    db
      .prepare(
        "SELECT count(*) n FROM offer_circulation WHERE case_id=? AND revision=? AND price_pence=?",
      )
      .get("FG-CONV-001", row.revision, row.price_pence).n,
    1,
  );
  assert.equal(
    db
      .prepare("SELECT status FROM offer WHERE case_id=? AND revision=?")
      .get("FG-CONV-001", row.revision).status,
    "proposed",
  );
  console.log(
    "Signed estate circulation recorded once at",
    price,
    "with both client decisions outstanding.",
  );
} finally {
  db.close();
}
