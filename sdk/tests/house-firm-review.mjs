// Disposable --firm-review factory only. Both roles use the same browser
// profile. Never retry an invocation after an uncertain model response.
import { DatabaseSync } from "node:sqlite";
import assert from "node:assert/strict";
import { readFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { chromium } from "playwright";
const [root, url, out] = process.argv.slice(2);
assert.equal(new URL(url).hostname, "127.0.0.1");
mkdirSync(out, { recursive: true, mode: 0o700 });
const project = join(root, "session/workspace/project");
const read = (file) => JSON.parse(readFileSync(join(project, file), "utf8"));
const { identities } = read("deployment.json");
const { public: published } = read("profile.json");
const manifest = (name) =>
  JSON.parse(read("releases/" + name + ".json").manifest);
for (const side of ["buyer", "seller"]) {
  const firm = side + "_conveyancer";
  const analyst = side + "_analyst";
  for (const target of [analyst, side + "_model"]) {
    assert.deepEqual(
      Object.keys(identities).filter((name) =>
        identities[name].scopes.includes("invoke:" + target),
      ),
      [firm],
    );
    assert(!Object.values(published).some(([route]) => route === target));
  }
  const config = read(side + "_model/config.json");
  assert.equal(config.actor, firm);
  assert.deepEqual(config.tools, []);
  const grants = manifest(analyst).max_grants;
  assert.equal(grants.filter((g) => g.startsWith("tool:plan:")).length, 1);
  for (const grant of grants) {
    assert(identities[firm].scopes.includes(grant));
    assert(manifest("review").max_grants.includes(grant));
  }
}
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
});
try {
  const context = await browser.newContext({
    viewport: { width: 1440, height: 990 },
  });
  context.setDefaultTimeout(65000);
  const tabs = {};
  for (const name of [
    "buyer",
    "seller",
    "estate_agent",
    "buyer_conveyancer",
    "seller_conveyancer",
  ]) {
    const page = await context.newPage();
    tabs[name] = page;
    await page.goto(url);
    await page
      .getByLabel("Invite code", { exact: true })
      .fill(
        readFileSync(
          join(root, "session/workspace/invitations", name),
          "utf8",
        ).trim(),
      );
    await page.getByRole("button", { name: "Open workspace" }).click();
    await page.getByText("Case overview", { exact: true }).waitFor();
    await page.waitForLoadState("networkidle");
    if (name.includes("_"))
      assert.equal(await page.locator(".live-queue li").count(), 9);
    console.log(name, "ready");
  }
  for (const [side, doc, privateTitle, expected] of [
    [
      "buyer",
      "Mortgage offer summary",
      "Fixtures and fittings",
      "AI found the fee allowance",
    ],
    [
      "seller",
      "Fixtures and fittings",
      "Mortgage offer summary",
      "AI found exclusions",
    ],
  ]) {
    const page = tabs[side + "_conveyancer"];
    await page.bringToFront();
    const button = (name) => page.getByRole("button", { name });
    await button(doc).waitFor();
    assert.equal(await button(privateTitle).count(), 0);
    assert.equal(
      await tabs.estate_agent.getByRole("button", { name: doc }).count(),
      0,
    );
    await button(doc).click();
    const open = button("Open review task");
    await open.waitFor();
    const start = Date.now();
    const response = page.waitForResponse("**/invoke/matter_portfolio.review");
    await open.click();
    assert.equal((await response).status(), 200);
    const finding = button(/AI found|AI inconclusive/);
    await finding.waitFor();
    const text = await finding.innerText();
    console.log(side, text, Date.now() - start, "ms");
    assert(text.includes(expected) || text.includes("AI inconclusive"));
    assert.equal(await button("Record document review").count(), 0);
    for (const width of [1440, 390]) {
      await page.setViewportSize({ width, height: width === 1440 ? 990 : 844 });
      await finding.scrollIntoViewIfNeeded();
      assert(
        await page.evaluate(
          () => document.documentElement.scrollWidth <= innerWidth + 1,
        ),
      );
      await page.screenshot({
        path: join(out, side + "-" + width + ".png"),
        fullPage: true,
      });
    }
    const reviewed = () => {
      const db = new DatabaseSync(join(project, "sql/business.sqlite"), {
        readOnly: true,
      });
      try {
        return db
          .prepare(
            "SELECT reviewed FROM matter_document_review_current WHERE case_id=? AND actor=? AND document_id=? AND revision=?",
          )
          .get(
            "CASE-01",
            side + "_conveyancer",
            side === "buyer" ? "lender" : "fixtures",
            1,
          ).reviewed;
      } finally {
        db.close();
      }
    };
    assert.equal(reviewed(), 0);
    if (text.includes(expected)) {
      await finding.click();
      await page
        .getByRole("status")
        .filter({ hasText: /^Complete$/ })
        .waitFor();
      assert.equal(await finding.count(), 0);
      assert.equal(await page.getByText("Awaiting your action").count(), 0);
      assert.equal(reviewed(), 1);
      console.log(side, "human confirmation recorded");
    }
  }
} finally {
  await browser.close();
}
