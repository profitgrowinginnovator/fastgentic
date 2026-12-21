// Local synthetic case with immutable sources and real model execution.
import { DatabaseSync } from "node:sqlite";
import { chromium } from "playwright";
import assert from "node:assert/strict";
import { mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
const [root, out] = process.argv.slice(2);
const url = readFileSync(join(root, "url"), "utf8").trim();
assert.equal(new URL(url).hostname, "127.0.0.1");
const tokens = JSON.parse(
  readFileSync(join(root, "project/test-invitations.json")),
);
mkdirSync(out, { recursive: true });
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
});
try {
  for (const role of ["buyer_conveyancer", "seller_conveyancer"]) {
    const context = await browser.newContext({
      viewport: { width: 1440, height: 940 },
    });
    const page = await context.newPage();
    page.setDefaultTimeout(100000);
    const button = (name) => page.getByRole("button", { name, exact: true });
    const label = "Review legal evidence";
    page.on("response", (r) => {
      if (r.status() >= 400) console.log(new URL(r.url()).pathname, r.status());
    });
    try {
      await page.goto(url);
      await page.getByLabel("Invitation file", { exact: true }).setInputFiles({
        name: "invitation",
        mimeType: "text/plain",
        buffer: Buffer.from(tokens[role]),
      });
      await button("Open workspace").click();
      await page.getByText("Case overview", { exact: true }).waitFor();
      await page.waitForLoadState("networkidle");
      assert.equal(
        await page
          .getByText("Some tasks could not be checked.", { exact: false })
          .count(),
        0,
      );
      if (role !== "buyer_conveyancer") {
        assert.equal(await button(label).count(), 0);
        console.log("No buyer research offered to seller firm");
        continue;
      }
      await button(label).click();
      const draft = page.getByText("Evidence review · Draft", { exact: true });
      await draft.waitFor();
      const source = page.getByText(/^(property-form|title-register)$/);
      await source.first().waitFor();
      await page.screenshot({ path: join(out, "draft.png"), fullPage: true });
      const question =
        "Which written consent is absent from the title register?";
      const composer = page.getByRole("textbox", { name: "Message" });
      await composer.fill(question);
      const pending = page.waitForResponse(
        (r) => new URL(r.url()).pathname === "/conversation-turn",
      );
      await button("Send").click();
      const response = await pending;
      assert.equal(response.status(), 200);
      assert.equal(response.request().postDataJSON().input.question, question);
      await page.getByText(question, { exact: true }).last().waitFor();
      await draft.last().waitFor();
      await page
        .locator(".conversation-body .assistant-turn p")
        .first()
        .waitFor();
      const turn = await response.json();
      // Do not open SQLite while the WASI provider owns a write transaction.
      await page
        .locator(".fg-webchat [role=status]")
        .filter({ hasText: /^Complete$/ })
        .first()
        .waitFor();
      await source.last().waitFor();
      await page.waitForLoadState("networkidle");
      const db = new DatabaseSync(
        join(root, "project/state/executions.sqlite"),
        { readOnly: true },
      );
      try {
        const query = db.prepare(
          "SELECT receipt FROM effects WHERE execution=? AND target='model-compose' AND state='receipt'",
        );
        const row = query.get(turn.execution);
        assert.ok(row);
        const manifest = JSON.parse(
          readFileSync(
            new URL(
              "../../examples/house-buying/knowledge/documents/index.json",
              import.meta.url,
            ),
          ),
        );
        const reads = db
          .prepare(
            "SELECT receipt FROM effects WHERE execution=? AND target='collection' AND state='receipt'",
          )
          .all(turn.execution);
        assert.equal(reads.length, 2);
        const sources = reads.map(
          ({ receipt }) =>
            JSON.parse(Buffer.from(JSON.parse(receipt).completed).toString())
              .citation,
        );
        for (const name of ["property-form", "title-register"]) {
          const original = manifest.find((entry) => entry.id === name);
          const source = sources.find((entry) => entry.id === original.sha256);
          assert.equal(source.version, original.version);
          assert.equal(source.locator.sha256, original.sha256);
          assert.equal(source.locator.mime, "text/markdown");
        }
        const model = JSON.parse(
          Buffer.from(JSON.parse(row.receipt).completed).toString(),
        );
        assert.equal(
          model.model,
          "a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a",
        );
        assert.ok(model.tokens.input > 0 && model.tokens.output > 0);
        assert.ok(
          model.citations.some(
            (c) => c.id === "title-register" && c.version === 1,
          ),
        );
        await page.getByText(model.text, { exact: true }).last().waitFor();
        await page
          .getByText(model.citations[0].id, { exact: true })
          .last()
          .waitFor();
      } finally {
        db.close();
      }
      await page.waitForLoadState("networkidle");
      await page.screenshot({
        path: join(out, "follow-up.png"),
        fullPage: true,
      });
      console.log("Cited draft and follow-up rendered");
    } catch (err) {
      console.log((await page.locator("body").innerText()).slice(-600));
      throw err;
    } finally {
      await context.close();
    }
  }
} finally {
  await browser.close();
}
