// Focused qualification of the signed receiver and the three real human decision routes.
// Uses explicitly synthetic support summaries on a fresh, isolated funding profile.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { invokeDelivery } from "./invoke-delivery.mjs";
import { withGateway } from "./browser-session.mjs";
if (!process.argv[2])
  throw Error("Supply a newly prepared private funding profile");
const work = resolve(process.argv[2]),
  firm = join(work, "buyerfunding"),
  case_id = "FG-CONV-001";
const findings = ["missing_certificate", "covenant_consent", "gifted_deposit"];
const collected = process.argv[3] === "--collected-revised";
if (process.argv[3] && !collected)
  throw Error(
    "Expected --collected-revised for a visitor with verified firm evidence",
  );
const revision = collected ? 2 : 1;
const summaries = new Map();
if (collected) {
  const db = new DatabaseSync(join(firm, "sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    for (const row of db
      .prepare(
        "SELECT finding,summary FROM review_support WHERE case_id=? AND revision=?",
      )
      .all(case_id, revision)) {
      assert.ok(
        row.summary.startsWith(
          row.finding === "gifted_deposit" ? "Claimed gift " : "Accepted ",
        ),
      );
      summaries.set(row.finding, row.summary);
    }
    assert.equal(summaries.size, 3);
  } finally {
    db.close();
  }
} else
  for (const finding of findings) {
    const summary = "Synthetic receiver qualification · " + finding,
      attestation = createHash("sha256").update(summary).digest("hex");
    summaries.set(finding, summary);
    const input = { case_id, revision, finding, summary, attestation };
    const r = await invokeDelivery(
      firm,
      "buyerfunding",
      "support_delivery",
      "receive_support",
      input,
    );
    assert.equal(r.attestation, attestation);
  }
await withGateway(work, "buyerfunding", async (url, browser) => {
  for (const [role, allowed] of [
    ["buyer_firm", findings.slice(0, 2)],
    ["aml_specialist", findings.slice(2)],
    ["buyer", []],
  ]) {
    const context = await browser.newContext();
    try {
      const page = await context.newPage();
      page.setDefaultTimeout(150000);
      const key = readFileSync(join(work, "credentials", role), "utf8");
      await page.goto(url);
      await page.getByLabel("Role credential").fill(key);
      const button = (name) => page.getByRole("button", { name, exact: true });
      await button("Open workspace").click();
      await button("Read accepted offer").click();
      await page.getByRole("heading", { name: "Offer details" }).waitFor();
      const post = (path, token, data) =>
        context.request.post(url + path, {
          headers: { Authorization: "Bearer " + token },
          data,
          timeout: 90000,
        });
      const token = (await (await post("/local-access-token", key, {})).json())
        .access_token;
      for (const action of [
        "receive_support",
        role === "aml_specialist" ? "clear_finding" : "clear_gift",
      ]) {
        const res = await post("/invoke/buyerfunding." + action, token, {
          case_id,
          revision,
        });
        assert.ok(
          [403, 404].includes(res.status()),
          action + " returned " + res.status(),
        );
      }
      if (role === "buyer")
        assert.equal(
          await page
            .getByRole("combobox", { name: "Finding", exact: true })
            .count(),
          0,
        );
      for (const finding of allowed) {
        await page
          .getByRole("combobox", { name: "Finding", exact: true })
          .selectOption(finding);
        await button("Read review evidence").click();
        await page
          .getByText(summaries.get(finding), {
            exact: true,
          })
          .waitFor();
        await button("Approve this finding").click();
        await page.getByText(/Decision recorded · (?:local|resident)-[0-9]+-[0-9]+/).waitFor();
        assert.ok(await button("Approve this finding").isDisabled());
        console.log(
          role,
          finding,
          await page.getByText(/Decision recorded · (?:local|resident)-[0-9]+-[0-9]+/).innerText(),
        );
      }
    } finally {
      await context.close();
    }
  }
});
const db = new DatabaseSync(join(firm, "sql/business.sqlite"), {
  readOnly: true,
});
try {
  assert.equal(
    db
      .prepare(
        "SELECT count(*) n FROM review_clearance WHERE case_id=? AND offer_revision=?",
      )
      .get(case_id, revision).n,
    3,
  );
} finally {
  db.close();
}
