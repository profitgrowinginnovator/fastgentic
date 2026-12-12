// Race independent, equally qualified conveyancers against the same stale inbox revision.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";
import { withGateway } from "./browser-session.mjs";
import { services } from "../../services.mjs";
import { startLegalModel } from "../buyerlegal/model.mjs";
const work = process.argv[2] && resolve(process.argv[2]);
if (!work)
  throw Error("Supply a freshly prepared private buyer-legal workspace");
const procs = services();
try {
  await startLegalModel(procs);
  await withGateway(work, "buyerlegal", async (url, browser) => {
    async function login(file) {
      const page = await (await browser.newContext()).newPage();
      page.setDefaultTimeout(150000);
      await page.goto(url);
      await page
        .getByLabel("Role credential")
        .fill(readFileSync(join(work, file), "utf8"));
      await page.getByRole("button", { name: "Open workspace" }).click();
      await page.getByRole("heading", { name: "Contract review" }).waitFor();
      return page;
    }
    const operator = await login("operator.token");
    await operator
      .getByLabel("Original contract DOCX")
      .setInputFiles(
        fileURLToPath(
          new URL("../buyerlegal/documents/original.docx", import.meta.url),
        ),
      );
    await operator
      .getByRole("button", { name: "Open contract review" })
      .click();
    await operator
      .locator("code")
      .or(operator.getByRole("alert"))
      .first()
      .waitFor();
    if (await operator.getByRole("alert").count())
      throw Error(
        "Claim race offer failed: " +
          (await operator.getByRole("alert").allTextContents()),
      );
    const task = await operator.locator("code").innerText();
    const pages = await Promise.all(
      ["reviewer", "relief"].map((r) => login("credentials/" + r)),
    );
    for (const page of pages) {
      await page
        .getByRole("button", { name: "Refresh contract inbox" })
        .click();
      assert.equal(await page.locator("samp").innerText(), task);
    }
    const results = await Promise.all(
      pages.map(async (page) => {
        const reply = page.waitForResponse(
          (r) =>
            r.url() === url + "/workforce/review" &&
            r.request().postDataJSON()?.task === task,
        );
        await page
          .getByRole("button", { name: "Claim contract review" })
          .click();
        return (await reply).status();
      }),
    );
    assert.equal(results.filter((s) => s === 200).length, 1);
    assert.ok(results.every((s) => [200, 422, 429].includes(s)));
    const winner = results.indexOf(200),
      loser = pages[1 - winner];
    await loser.getByRole("alert").waitFor();
    // The local single-owner gateway may throttle the other concurrent request.
    // Re-submit the very same stale revision after the winning request has settled.
    await pages[winner]
      .getByRole("button", { name: "Retrieve original contract" })
      .waitFor();
    const denied = await loser.evaluate(
      async ({ seed, task }) => {
        const post = (path, key, body) =>
          fetch(path, {
            method: "POST",
            headers: {
              Authorization: "Bearer " + key,
              "Content-Type": "application/json",
            },
            body: JSON.stringify(body),
            signal: AbortSignal.timeout(30000),
          });
        const auth = await post("/local-access-token", seed, {});
        if (!auth.ok) throw Error("Failed test credential exchange");
        return (
          await post("/workforce/review", (await auth.json()).access_token, {
            task,
            revision: 0,
          })
        ).status;
      },
      {
        seed: readFileSync(
          join(work, "credentials", ["reviewer", "relief"][1 - winner]),
          "utf8",
        ),
        task,
      },
    );
    assert.equal(denied, 422);
    await loser.getByRole("button", { name: "Refresh contract inbox" }).click();
    await loser.waitForFunction(
      () =>
        document
          .querySelector("section[aria-busy]")
          ?.getAttribute("aria-busy") === "false",
    );
    assert.equal(
      await loser
        .getByRole("button", { name: "Claim contract review" })
        .count(),
      0,
    );
    const db = new DatabaseSync(
      join(work, "buyerlegal/.fastgentic/fixture/workforce/workforce.db"),
      { readOnly: true },
    );
    try {
      const row = db
        .prepare("SELECT assignee,revision FROM offer WHERE task=?")
        .get(task);
      assert.equal(
        db
          .prepare(
            "SELECT count(*) n FROM review_history WHERE task=? AND action='claim'",
          )
          .get(task).n,
        1,
      );
      assert.deepEqual(
        [row.assignee, row.revision],
        [["reviewer", "relief"][winner], 1],
      );
      console.log(
        "Two independent browser claims",
        task,
        results,
        "single recorded assignee",
        row.assignee,
        "revision",
        row.revision,
      );
    } finally {
      db.close();
    }
  });
} finally {
  await procs.close();
}
