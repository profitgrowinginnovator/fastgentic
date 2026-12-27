import { finishBrowserCheck } from "../../scripts/demos/webchat-exit.mjs";
import { offeredAction } from "./house-actions.mjs";
// Isolated synthetic project only. Do not supply real firm keys to this test.
import { fileURLToPath } from "node:url";
import { observeDelivery, verifyDelivery } from "./house-auto-delivery.mjs";
import { interruptJournal } from "./house-journal-interrupt.mjs";
import { chromium } from "playwright";
import assert from "node:assert/strict";
import { verifyReceipt } from "./house-signature-proofs.mjs";
import { DatabaseSync } from "node:sqlite";
import { join } from "node:path";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
const [root, out, mode, receiver] = process.argv.slice(2);
const resume = mode === "resume";
const prepared = mode === "prepared";
const installed = mode === "factory" || resume || prepared;
const workspace = prepared
  ? join(root, "workspace")
  : installed
    ? join(root, "session/workspace")
    : root;
const project = join(workspace, "project"),
  read = (name) => JSON.parse(readFileSync(join(project, name)));
const url = prepared
  ? process.argv[6]
  : readFileSync(join(root, "url"), "utf8").trim();
assert.equal(new URL(url).hostname, "127.0.0.1");
const roles = [
  "buyer",
  "seller",
  "estate_agent",
  "buyer_conveyancer",
  "seller_conveyancer",
];
const tokens = installed
    ? Object.fromEntries(
        roles.map((role) => [
          role,
          readFileSync(
            prepared
              ? join(root, "credentials/website", role)
              : join(workspace, "invitations", role),
            "utf8",
          ).trim(),
        ]),
      )
    : read("test-invitations.json"),
  assignments = read("public-signers.json");
assert.deepEqual(
  assignments.map((a) => a.subject.format),
  ["docx", "pmd"],
);
const db = new DatabaseSync(join(project, "sql/business.sqlite"), {
  readOnly: true,
});
if (installed && !resume)
  for (const { subject, expires_ms } of assignments) {
    for (const dir of ["incoming", "publications", "subjects", "peer-subjects"])
      assert(!existsSync(join(project, dir, subject.reviewed)));
    assert.equal(
      db
        .prepare("SELECT expires_ms FROM signature_assignment WHERE task=?")
        .get(subject.task).expires_ms,
      expires_ms,
    );
  }
const receipt = db.prepare(
  "SELECT proof,digest FROM signature_receipt WHERE task=? AND actor=?",
);
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
});
mkdirSync(out, { recursive: true });
const audits = resume
  ? JSON.parse(readFileSync(join(out, "accessibility.json")))
  : {};
async function audit(page, name) {
  if (!process.env.AXE_SCRIPT) return;
  if (!(await page.evaluate(() => !!window.axe)))
    await page.evaluate(readFileSync(process.env.AXE_SCRIPT, "utf8"));
  audits[name] = await page.evaluate(async () => {
    const { violations } = await window.axe.run(document, {
      runOnly: {
        type: "tag",
        values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"],
      },
    });
    return violations.map((v) => ({
      rule: v.id,
      impact: v.impact,
      targets: v.nodes.map((node) => node.target),
    }));
  });
  writeFileSync(
    join(out, "accessibility.json"),
    JSON.stringify(audits, null, 2),
  );
}
try {
  if (installed && !resume)
    for (const role of roles) {
      const context = await browser.newContext({
        viewport: { width: 1440, height: 980 },
      });
      try {
        const page = await context.newPage();
        page.setDefaultTimeout(45000);
        const errors = [];
        page.on("response", (r) => {
          if (r.status() >= 400)
            errors.push([new URL(r.url()).pathname, r.status()]);
        });
        await page.goto(url);
        await page
          .getByLabel("Invite code", { exact: true })
          .fill(tokens[role]);
        await page.getByRole("button", { name: "Open workspace" }).click();
        await page.getByText("Case overview", { exact: true }).waitFor();
        await page.waitForLoadState("networkidle");
        const personal = ["buyer", "seller"].includes(role);
        assert.equal(
          await page.getByRole("button", { name: "Next", exact: true }).count(),
          personal ? 0 : 1,
        );
        assert.equal(
          await page
            .getByRole("button", { name: "Review and sign", exact: true })
            .count(),
          role === "buyer_conveyancer" ? 1 : 0,
        );
        assert.deepEqual(errors, []);
        await page.screenshot({
          path: join(out, role + "-first-entry.png"),
          fullPage: true,
        });
        await audit(page, role);
        console.log("Verified fresh entry", role);
      } finally {
        await context.close();
      }
    }
  for (const a of assignments)
    for (const side of ["author", "peer"]) {
      const peer = side === "peer",
        role = a[side],
        action = peer
          ? "Countersign reviewed document"
          : "Sign reviewed document",
        label = peer ? "Review and countersign" : "Review and sign";
      const prior = receipt.get(a.subject.task, role);
      if (resume && prior) {
        verifyReceipt(
          a,
          side,
          prior,
          peer ? receipt.get(a.subject.task, a.author) : undefined,
        );
        if (peer && receiver) verifyDelivery(receiver, a, db);
        continue;
      }
      const imported = db
        .prepare("SELECT digest FROM revision_import WHERE task=?")
        .get(a.subject.task);
      if (imported) assert.equal(imported.digest, a.subject.reviewed);
      const context = await browser.newContext({
        viewport: { width: 1440, height: 980 },
      });
      const page = await context.newPage();
      page.setDefaultTimeout(45000);
      const button = (name) => page.getByRole("button", { name, exact: true });
      const errors = [];
      page.on("response", (r) => {
        if (r.status() >= 400)
          errors.push([new URL(r.url()).pathname, r.status()]);
      });
      try {
        assert.equal(receipt.get(a.subject.task, role), undefined);
        await page.goto(url);
        await page
          .getByLabel("Invite code", { exact: true })
          .fill(tokens[role]);
        await button("Open workspace").click();
        await page.getByText("Case overview", { exact: true }).waitFor();
        await page.waitForLoadState("networkidle");
        await (await offeredAction(page, label)).click();
        const format = a.subject.format;
        const file = (version) =>
          prepared && version === "reviewed"
            ? join(
                process.env.FASTGENTIC_PACKAGE,
                "samples",
                "reviewed." + format,
              )
            : fileURLToPath(
                new URL(
                  "../../examples/house-buying/" +
                    (format === "docx" ? "buyerlegal" : "signing") +
                    "/documents/" +
                    version +
                    "." +
                    format,
                  import.meta.url,
                ),
              );
        const checkDownload = async (version) => {
          const link = page.getByRole("link", { name: "Download " + version });
          await link.waitFor({ timeout: 12000 });
          const [download] = await Promise.all([
            page.waitForEvent("download"),
            link.click(),
          ]);
          assert.deepEqual(
            readFileSync(await download.path()),
            readFileSync(file(version)),
          );
        };
        await checkDownload("original");
        if (!peer && !imported) {
          await page
            .getByLabel("Reviewed " + format.toUpperCase(), { exact: true })
            .setInputFiles(file("reviewed"));
          await button("Upload reviewed file").click();
        }
        await checkDownload("reviewed");
        if (installed)
          for (const dir of [
            "incoming",
            "publications",
            "subjects",
            "peer-subjects",
          ])
            assert.deepEqual(
              readFileSync(join(project, dir, a.subject.reviewed)),
              readFileSync(file("reviewed")),
            );
        if (!peer) {
          await button("Back to case").click();
          await button(label).click();
          await checkDownload("reviewed");
          assert.equal(await button("Upload reviewed file").count(), 0);
        }
        await audit(page, format + "-" + side + "-comparison");
        await page
          .locator("del")
          .filter({ hasText: "ten working days" })
          .waitFor();
        await page
          .locator("ins")
          .filter({ hasText: "fifteen working days" })
          .waitFor();
        await page.screenshot({
          path: join(out, format + "-" + side + "-comparison.png"),
          fullPage: true,
        });
        if (peer) {
          await page.setViewportSize({ width: 390, height: 844 });
          await button("Switch to dark mode").click();
          await page.screenshot({
            path: join(out, format + "-comparison-mobile-dark.png"),
            fullPage: true,
          });
          assert.ok(
            await page.evaluate(
              () => document.documentElement.scrollWidth <= innerWidth,
            ),
          );
          await audit(page, format + "-comparison-mobile-dark");
          await button("Switch to light mode").click();
          await page.setViewportSize({ width: 1440, height: 980 });
        }
        await page.getByText("File fingerprints", { exact: false }).click();
        for (const digest of [a.subject.original, a.subject.reviewed])
          await page.getByText(new RegExp(digest)).waitFor();
        const [start] = await Promise.all([
          process.env.TEST_JOURNAL_DISCONNECT === "1"
            ? page.waitForResponse(
                (response) =>
                  new URL(response.url()).pathname ===
                  "/invoke/document_signing." +
                    (peer ? "countersign_revision" : "sign_revision"),
              )
            : Promise.resolve(),
          button("Continue to confirmation").click(),
        ]);
        await button(action).waitFor();
        if (start)
          await interruptJournal(
            url,
            tokens[role],
            project,
            (await start.json()).execution,
          );
        await page.screenshot({
          path: join(out, a.subject.format + "-" + side + "-request.png"),
          fullPage: true,
        });
        assert.equal(
          await page.getByRole("form", { name: "Message composer" }).count(),
          0,
        );
        if (peer) {
          for (const [width, height, theme] of [
            [1440, 980, "dark"],
            [390, 844, "dark"],
            [390, 844, "light"],
          ]) {
            await page.setViewportSize({ width, height });
            if (await button("Switch to " + theme + " mode").count())
              await button("Switch to " + theme + " mode").click();
            await button(action).scrollIntoViewIfNeeded();
            await page.screenshot({
              path: join(
                out,
                a.subject.format +
                  "-" +
                  side +
                  "-" +
                  width +
                  "-" +
                  theme +
                  ".png",
              ),
              fullPage: true,
            });
            assert.ok(
              await page.evaluate(
                () => document.documentElement.scrollWidth <= innerWidth,
              ),
            );
          }
          await page.setViewportSize({ width: 1440, height: 980 });
        }
        await audit(page, format + "-" + side + "-confirmation");
        const confirm = async () => {
          await button(action).click();
          await page
            .getByText(
              peer ? "Countersignature recorded" : "Signature recorded",
              {
                exact: true,
              },
            )
            .waitFor();
          await page.waitForLoadState("networkidle");
        };
        if (peer && prepared) {
          const delivery = db.prepare(
            "SELECT digest FROM delivery_receipt WHERE task=?",
          );
          assert.equal(delivery.get(a.subject.task), undefined);
          await confirm();
          // Signature confirmation and receiver acknowledgement commit
          // separately. Observe the receipt without ever sending a second
          // approval, signature or delivery request.
          const deadline = performance.now() + 45000;
          while (!delivery.get(a.subject.task) && performance.now() < deadline)
            await page.waitForTimeout(250);
          verifyDelivery(
            receiver,
            a,
            db,
            join(project, "dispatch/receiver-key"),
          );
        } else if (peer && receiver)
          await observeDelivery(receiver, a, db, confirm);
        else await confirm();
        const row = receipt.get(a.subject.task, role);
        verifyReceipt(
          a,
          side,
          row,
          peer ? receipt.get(a.subject.task, a.author) : undefined,
        );
        await page.getByText(row.digest, { exact: true }).waitFor();
        await page.screenshot({
          path: join(out, a.subject.format + "-" + side + "-receipt.png"),
          fullPage: true,
        });
        await button("Back to case").click();
        await page.getByText("Case overview", { exact: true }).waitFor();
        await page.waitForLoadState("networkidle");
        assert.equal(
          await button(label).count(),
          !peer && a.subject.format === "docx" ? 1 : 0,
        );
        assert.deepEqual(errors, []);
        console.log("Verified", a.subject.format, side, row.digest);
      } catch (e) {
        console.log(
          errors,
          (await page.locator("body").innerText()).slice(-500),
        );
        throw e;
      } finally {
        await context.close();
      }
    }
} finally {
  db.close();
  await browser.close();
}

for (const [name, issues] of Object.entries(audits))
  assert.deepEqual(issues, [], name);

finishBrowserCheck();
