import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { withGateway } from "./browser-session.mjs";

export async function checkHandover(work, evidenceDir, phase, revision) {
  const db = new DatabaseSync(join(work, "coordinator/sql/business.sqlite"), {
    readOnly: true,
  });
  const note = "Synthetic handover to buyer at Willow Avenue";
  const digest = createHash("sha256")
    .update(
      JSON.stringify([
        "fastgentic.key-handover.v1",
        "FG-CONV-001",
        revision,
        note,
      ]),
    )
    .digest("hex");
  try {
    await withGateway(work, "coordinator", async (url, browser) => {
      const role = phase === "recovered" ? "buyer" : "estate_agent";
      const seed = readFileSync(join(work, "credentials", role), "utf8");
      const ctx = await browser.newContext();
      const page = await ctx.newPage();
      page.setDefaultTimeout(30000);
      await page.goto(url);
      await page.getByLabel("Role credential").fill(seed);
      await page.getByRole("button", { name: "Open workspace" }).click();
      await page.getByRole("button", { name: "Refresh case" }).click();
      await page.getByRole("heading", { name: "Sale progress" }).waitFor();
      const button = page.getByRole("button", { name: "Record key handover" });
      if (phase === "completed") {
        await page.getByLabel("Key handover reference").fill(note);
        await button.click();
        await page.getByText(/Key handover recorded ·/).waitFor();
        await page.screenshot({
          path: join(evidenceDir, "estate-key-handover.png"),
        });
      } else {
        assert.equal(await button.count(), 0);
        const post = (path, key, data) =>
          fetch(url + path, {
            method: "POST",
            headers: {
              "Content-Type": "application/json",
              Authorization: "Bearer " + key,
            },
            body: JSON.stringify(data),
            signal: AbortSignal.timeout(30000),
          });
        const session = await post("/local-access-token", seed, {});
        assert.equal(session.status, 200);
        const reply = await post(
          "/invoke/coordinator.release_keys",
          (await session.json()).access_token,
          { case_id: "FG-CONV-001", revision, evidence: digest },
        );
        if (phase === "recovered") {
          assert.equal(reply.status, 403);
          await page
            .getByText("Key handover recorded", { exact: true })
            .waitFor();
          assert.equal(await page.getByText(note, { exact: true }).count(), 0);
        } else {
          assert.equal(reply.status, 200);
          assert.equal((await reply.json()).status, "failed");
        }
      }
    });
    const receipts = db
      .prepare(
        "SELECT evidence FROM completion_event WHERE case_id=? AND revision=? AND event='keys_released'",
      )
      .all("FG-CONV-001", revision);
    assert.deepEqual(
      receipts.map((r) => r.evidence),
      phase === "pending" ? [] : [digest],
    );
    console.log(
      "Browser key handover",
      phase,
      "revision",
      revision,
      "receipts",
      receipts.length,
    );
  } finally {
    db.close();
  }
}
