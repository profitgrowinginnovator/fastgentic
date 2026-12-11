// Reauthenticate each participant to a replacement gateway for the registered visitor case.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { refreshCase, withGateway } from "./browser-session.mjs";
if (!process.argv[2]) throw Error("Supply the registered visitor directory");
const root = resolve(process.argv[2]),
  work = join(root, "sale");
const db = new DatabaseSync(join(work, "coordinator/state/executions.sqlite"), {
  readOnly: true,
});
try {
  await withGateway(
    work,
    "coordinator",
    async (url, browser) => {
      let sequence;
      for (const role of [
        "buyer",
        "seller",
        "buyer_firm",
        "seller_firm",
        "estate_agent",
      ]) {
        const page = await browser.newPage();
        page.setDefaultTimeout(150000);
        await page.goto(url);
        await page
          .getByLabel("Role credential")
          .fill(readFileSync(join(work, "credentials", role), "utf8"));
        await page.getByRole("button", { name: "Open workspace" }).click();
        await refreshCase(page);
        await page
          .getByText("Key handover recorded", { exact: true })
          .waitFor();
        const region = page.getByRole("region", { name: "Sale progress" });
        assert.deepEqual(await region.locator("dd").allTextContents(), [
          "FG-CONV-001",
          "registered",
          "£615,000.00",
          "2",
          "2",
        ]);
        const execution = await page.locator("main code").innerText();
        const record = JSON.parse(
          db.prepare("SELECT record FROM executions WHERE id=?").get(execution)
            .record,
        );
        const profile = JSON.parse(
          readFileSync(join(work, "coordinator/deployment.json")),
        );
        assert.equal(record.actor, profile.identities[role].actor);
        assert.equal(record.route, "assigned_case");
        const row = JSON.parse(record.output_json);
        assert.deepEqual(Object.keys(row).sort(), [
          "case_id",
          "exchange_ready",
          "instructed",
          "keys_released",
          "price_pence",
          "revision",
          "sequence",
          "stage",
        ]);
        assert.equal(row.keys_released, 1);
        assert.ok(row.sequence > 0);
        if (sequence !== undefined) assert.equal(row.sequence, sequence);
        sequence = row.sequence;
        console.log(
          role,
          execution,
          "registered, sequence",
          sequence,
          "one handover",
        );
      }
    },
    join(root, "web"),
  );
} finally {
  db.close();
}
