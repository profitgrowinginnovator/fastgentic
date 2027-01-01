import plans from "./house-record-plan.cjs";
import { verifySources } from "./house-funding.mjs";
// Isolated synthetic sale. The browser is the only writer of settlement decisions.
// The upstream test fixture supplies funds and date events between decisions.
import assert from "node:assert/strict";
import { readFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { chromium } from "playwright";
const [root, out] = process.argv.slice(2);
const url = readFileSync(join(root, "url"), "utf8").trim();
assert.equal(new URL(url).hostname, "127.0.0.1");
const project = join(root, "project");
const invitations = JSON.parse(
  readFileSync(join(project, "test-invitations.json")),
);
const db = new DatabaseSync(join(project, "sql/business.sqlite"));
import {compileEvent} from "./record-events.mjs";
const coordinator=new URL("../../examples/house-buying/coordinator/",import.meta.url);
const json=name=>JSON.parse(readFileSync(new URL(name+".json",coordinator)));
function sql(name){
  const events=json("events");
  if(!Object.hasOwn(events,name))return plans.lookup(coordinator,"statements/"+name+"_set");
  const cap=json("records").capabilities[name];
  const operation=compileEvent(name,cap,json("receipts")[name],events[name]);
  assert.equal(operation.id,cap.config.statements[0].id);
  return operation.sql;
}
const hash = (s) => createHash("sha256").update(s).digest("hex");
const cid = "CASE-01";
// Refuse to inject fixtures unless all four synthetic mandates match.
for (const event of ["exchanged", "completed", "keys_released", "registered"]) {
  assert.equal(
    db
      .prepare(
        "SELECT evidence FROM matter_mandate WHERE tenant='local' AND case_id=? AND revision=1 AND event=?",
      )
      .get(cid, event)?.evidence,
    hash("synthetic:" + event),
  );
}
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
});
mkdirSync(out, { recursive: true });
const errors = [];
try {
  const check = db.prepare(
    "SELECT tenant,actor,evidence FROM matter_decision JOIN completion_event USING(case_id,revision,event,evidence) WHERE case_id=? AND revision=2 AND event=?",
  );
  async function act(actor, event, label) {
    const context = await browser.newContext({
      viewport: { width: 1440, height: 900 },
    });
    const page = await context.newPage();
    try {
      page.on("pageerror", (e) => errors.push(e.message));
      page.setDefaultTimeout(60000);
      await page.goto(url);
      await page.getByLabel("Invite code", { exact: true }).fill(invitations[actor]);
      const button = (name) => page.getByRole("button", { name, exact: true });
      await button("Open workspace").click();
      await page.getByText("Case overview", { exact: true }).waitFor();
      await page.waitForLoadState("networkidle");
      await page
        .getByRole("complementary", { name: "Assigned matters" })
        .getByRole("button", { name: /18 Willow Avenue/ })
        .click();
      const task = button("Review · " + label);
      await task.click();
      await button(label).waitFor();
      await page.screenshot({ path: join(out, event + ".png") });
      const response = page.waitForResponse(
        (r) => new URL(r.url()).pathname === "/presentation-action",
      );
      await button(label).click();
      assert.equal((await response).status(), 200);
      const evidence = hash("synthetic:revision2:" + event);
      await page.getByText(evidence, { exact: true }).waitFor();
      assert.deepEqual(
        { ...check.get(cid, event) },
        { tenant: "local", actor, evidence },
      );
      await button("Back to case").click();
      await page.getByText("Case overview", { exact: true }).waitFor();
      assert.equal(await task.count(), 0);
      await page.waitForLoadState("networkidle");
      console.log(actor, event, "confirmed");
    } catch (e) {
      console.error(
        event,
        await page
          .locator("body")
          .innerText()
          .then((t) => t.slice(-370)),
      );
      throw e;
    } finally {
      await context.close();
    }
  }
  assert.equal(
    db.prepare("SELECT count(*) AS n FROM matter_decision").get().n,
    0,
  );

  for (const role of ["buyer", "seller"]) {
    const context = await browser.newContext({
      viewport: { width: 1440, height: 900 },
    });
    const page = await context.newPage();
    page.setDefaultTimeout(60000);
    try {
      await page.goto(url);
      await page.getByLabel("Invite code", { exact: true }).fill(invitations[role]);
      const button = (name) => page.getByRole("button", { name, exact: true });
      await button("Open workspace").click();
      const summary = "Revised offer · £620,000.00 · Revision 2";
      await page.getByText(summary, { exact: true }).waitFor();
      await page.waitForLoadState("networkidle");
      await button("Review revised offer").click();
      await button("Accept revised offer").waitFor();
      await button("Decline revised offer").waitFor();
      await page.getByText(summary, { exact: true }).waitFor();
      await page.screenshot({ path: join(out, role + "-price.png") });
      await button("Accept revised offer").click();
      await page
        .getByText(
          role === "buyer" ? "Acceptance recorded" : "Both parties accepted",
          { exact: true },
        )
        .waitFor();
      await button("Back to case").click();
      await page.getByText("Case overview", { exact: true }).waitFor();
      await page.waitForLoadState("networkidle");
      assert.equal(await button("Review revised offer").count(), 0);
      assert.equal(
        db
          .prepare(
            "SELECT revision FROM offer WHERE case_id=? AND status='accepted'",
          )
          .get(cid).revision,
        role === "buyer" ? 1 : 2,
      );
      console.log(role, "consent and current price verified");
    } catch (error) {
      console.error(role, (await page.locator("body").innerText()).slice(-350));
      throw error;
    } finally {
      await context.close();
    }
  }
  assert.equal(
    db
      .prepare("SELECT count(*) AS n FROM matter_ready WHERE case_id=?")
      .get(cid).n,
    0,
  );
  await verifySources({ browser, project, url, invitations, out, db });
  // Synthetic external attestations for the new deal. Old approvals cannot settle it.
  db.exec("PRAGMA foreign_keys=ON; BEGIN");
  db.prepare("INSERT INTO completion_calendar VALUES(?,2,2,0)").run(cid);
  db.prepare(
    "INSERT INTO settlement VALUES(?,2,50000000,12100000,1000000,100000,15000000,47000000)",
  ).run(cid);
  for (const k of ["buyer_legal", "seller_legal"])
    db.prepare("INSERT INTO shared_fact VALUES(?,2,?,?)").run(
      cid,
      k,
      hash("synthetic:revision2:" + k),
    );
  for (const { actor, event } of db
    .prepare(
      "SELECT actor,event FROM matter_mandate WHERE case_id=? AND revision=1",
    )
    .all(cid)) {
    db.prepare("INSERT INTO matter_mandate VALUES('local',?,?,2,?,?)").run(
      actor,
      cid,
      event,
      hash("synthetic:revision2:" + event),
    );
  }
  db.exec("COMMIT");
  await act("coordinator", "exchanged", "Exchange contracts");
  assert.equal(
    db
      .prepare("SELECT count(*) AS n FROM matter_ready WHERE case_id=?")
      .get(cid).n,
    0,
  );
  // Synthetic fixture only. Never use this script against a live sale.
  assert.equal(
    db.prepare(sql("confirm_funds")).run(cid, 2, hash("fixture funds")).changes,
    1,
  );
  assert.equal(db.prepare(sql("date_reached")).run(cid, 2, 2).changes, 1);
  await act("coordinator", "completed", "Complete sale");
  await act("estate_agent", "keys_released", "Record key release");
  await act("registrar", "registered", "Record simulated registration");
  assert.equal(
    db.prepare("SELECT stage FROM portfolio_matter WHERE case_id=?").get(cid)
      .stage,
    "Registered",
  );
  assert.deepEqual(errors, []);
} finally {
  db.close();
  await browser.close();
}
