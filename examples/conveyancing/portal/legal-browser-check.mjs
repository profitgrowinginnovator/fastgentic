import assert from "node:assert/strict";
import { mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { withGateway } from "./browser-session.mjs";
import { services } from "../../services.mjs";
import { startLegalModel } from "../buyerlegal/model.mjs";
if (!process.argv[2]) throw Error("Supply a freshly prepared legal workspace");
const dir = resolve(process.argv[2]),
  procs = services();
const shots = join(dir, "screenshots");
mkdirSync(shots, { recursive: true });
try {
  await startLegalModel(procs);
  await withGateway(dir, "buyerlegal", async (url, browser) => {
    const errors = [];
    async function login(file) {
      const ctx = await browser.newContext();
      const page = await ctx.newPage();
      page.setDefaultTimeout(150000);
      page.on("pageerror", (e) => errors.push(e.message));
      await page.goto(url);
      await page
        .getByLabel("Role credential")
        .fill(readFileSync(join(dir, file), "utf8"));
      await page.getByRole("button", { name: "Open workspace" }).click();
      await page.getByRole("heading", { name: "Contract review" }).waitFor();
      return page;
    }
    const operator = await login("operator.token"),
      reviewer = await login("credentials/reviewer");
    const click = (page, name) =>
      page.getByRole("button", { name, exact: true }).click();
    assert.equal(
      await reviewer
        .getByRole("button", { name: "Open contract review" })
        .count(),
      0,
    );
    await click(operator, "Open contract review");
    const task = await operator.locator("code").innerText();
    await click(reviewer, "Refresh contract inbox");
    assert.equal(await reviewer.locator("samp").innerText(), task);
    await click(reviewer, "Claim contract review");
    await click(reviewer, "Research inspection period");
    const pending = await reviewer.locator("code").innerText();
    const token = readFileSync(join(dir, "operator.token"), "utf8");
    const forbidden = await fetch(url + "/resume", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: "Bearer " + token,
      },
      body: JSON.stringify({ execution: pending }),
      signal: AbortSignal.timeout(30000),
    });
    assert.ok(
      !forbidden.ok,
      "The case owner must not resume reviewer research",
    );
    await click(reviewer, "Cancel research");
    await reviewer.getByText("Research cancelled", { exact: true }).waitFor();
    const cancelled = await reviewer.locator("code").innerText();
    await click(reviewer, "Research inspection period");
    await click(reviewer, "Collect research");
    await reviewer
      .getByRole("heading", { name: "Research attached" })
      .waitFor();
    const parent = await reviewer.locator("code").innerText();
    assert.notEqual(cancelled, parent);
    assert.notEqual(task, parent);
    await reviewer.screenshot({ path: join(shots, "reviewer-research.png") });
    assert.deepEqual(errors, []);
    const work = join(dir, "buyerlegal/.fastgentic/fixture");
    const db = new DatabaseSync(join(work, "workforce/workforce.db"), {
      readOnly: true,
    });
    const store = new DatabaseSync(join(work, "state/executions.sqlite"), {
      readOnly: true,
    });
    try {
      const attached = db
        .prepare("SELECT * FROM research WHERE task=?")
        .all(task);
      assert.equal(attached.length, 1);
      assert.equal(attached[0].actor, "reviewer");
      const lookup = (id) =>
        JSON.parse(
          store.prepare("SELECT record FROM executions WHERE id=?").get(id)
            .record,
        );
      assert.equal(lookup(cancelled).status, "cancelled");
      assert.equal(lookup(parent).status, "completed");
      assert.equal(lookup(task).status, "waiting");
      assert.equal(lookup(task).actor, "engine");
      assert.equal(lookup(parent).actor, "reviewer");
      assert.equal(attached[0].execution, parent);
      assert.equal(lookup(attached[0].child).parent, parent);
      const assessed = JSON.parse(attached[0].result);
      assert.equal(
        assessed.model,
        "a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a",
      );
      assert.ok(assessed.tokens.input > 0 && assessed.tokens.output > 0);
      console.log(
        "Original review",
        task,
        "cancelled reviewer execution",
        cancelled,
        "completed reviewer execution",
        parent,
        "child",
        attached[0].child,
      );
    } finally {
      db.close();
      store.close();
    }
  });
} finally {
  await procs.close();
}
