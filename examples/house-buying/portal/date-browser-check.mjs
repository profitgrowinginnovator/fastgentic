import assert from "node:assert/strict";
import { join } from "node:path";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { withGateway, refreshCase } from "./browser-session.mjs";
export async function checkDates(work, shots, revision, web) {
  const planned = [
    ["buyer", 1, 30],
    ["seller", 1, 32],
    ["buyer", 2, 32],
  ];
  const journal = new DatabaseSync(
    join(work, "coordinator/sql/business.sqlite"),
    { readOnly: true },
  );
  let initial;
  try {
    initial = journal
      .prepare(
        "SELECT role,sequence,day FROM date_proposal WHERE case_id=? AND revision=? ORDER BY rowid",
      )
      .all("FG-CONV-001", revision)
      .map((row) => [row.role, row.sequence, row.day]);
    assert.deepEqual(
      initial,
      planned.slice(0, initial.length),
      "Existing date decisions belong to a different journey",
    );
  } finally {
    journal.close();
  }
  async function checkDecisions(url, browser) {
    const pages = {};
    for (const role of ["buyer", "seller", "buyer_firm", "seller_firm"]) {
      const page = await (await browser.newContext()).newPage();
      page.setDefaultTimeout(150000);
      pages[role] = page;
      await page.goto(url);
      await page
        .getByLabel("Role credential")
        .fill(readFileSync(join(work, "credentials", role), "utf8"));
      await page.getByRole("button", { name: "Open workspace" }).click();
      await refreshCase(page);
      await page
        .getByRole("button", { name: "Refresh completion dates" })
        .click();
      await page
        .getByText(
          initial.length === 3
            ? "Agreed completion · case day 32"
            : "Awaiting matching dates",
          { exact: true },
        )
        .waitFor();
    }
    async function propose(role, day) {
      const page = pages[role];
      await page.bringToFront();
      await page
        .getByRole("spinbutton", {
          name: "Proposed completion day",
          exact: true,
        })
        .fill(String(day));
      await page
        .getByRole("button", { name: "Propose completion day" })
        .click();
      await page
        .getByRole("region", { name: "Completion date" })
        .getByText("Case day " + day, { exact: true })
        .first()
        .waitFor();
    }
    for (const [role, sequence, day] of planned.slice(initial.length)) {
      await propose(role, day);
      if (role === "seller" && sequence === 1)
        await pages.seller
          .getByText("Awaiting matching dates", { exact: true })
          .waitFor();
    }
    for (const role of ["buyer_firm", "seller_firm"]) {
      const page = pages[role];
      await page.bringToFront();
      await page
        .getByRole("button", { name: "Refresh completion dates" })
        .click();
      await page
        .getByText("Agreed completion · case day 32", { exact: true })
        .waitFor();
      assert.equal(
        await page
          .getByRole("spinbutton", {
            name: "Proposed completion day",
            exact: true,
          })
          .count(),
        0,
      );
    }
    await pages.seller_firm.screenshot({
      path: join(shots, "agreed-completion-date.png"),
    });
  }
  await withGateway(work, "coordinator", checkDecisions, web);
  const db = new DatabaseSync(join(work, "coordinator/sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    assert.deepEqual(
      db
        .prepare(
          "SELECT role,sequence,day FROM date_proposal WHERE case_id=? AND revision=? ORDER BY rowid",
        )
        .all("FG-CONV-001", revision)
        .map((r) => [r.role, r.sequence, r.day]),
      [
        ["buyer", 1, 30],
        ["seller", 1, 32],
        ["buyer", 2, 32],
      ],
    );
    assert.equal(
      db
        .prepare(
          "SELECT due_day FROM completion_calendar WHERE case_id=? AND revision=?",
        )
        .get("FG-CONV-001", revision).due_day,
      32,
    );
    console.log(
      "Buyer and seller date proposals reconciled independently to case day 32",
      revision,
    );
  } finally {
    db.close();
  }
}
