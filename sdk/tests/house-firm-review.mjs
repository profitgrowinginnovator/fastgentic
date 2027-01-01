// Disposable --firm-review or --portfolio factory only. Both roles use the same browser
// profile. Never retry an invocation after an uncertain model response.
import { offeredAction } from "./house-actions.mjs";
import { finishBrowserCheck } from "../../scripts/demos/webchat-exit.mjs";
import { DatabaseSync } from "node:sqlite";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
import { readFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { chromium } from "playwright";
const [root, url, out, mode] = process.argv.slice(2);
const manual = mode === "--manual";
assert.equal(new URL(url).hostname, "127.0.0.1");
mkdirSync(out, { recursive: true, mode: 0o700 });
const prepared = process.argv[6] === "--prepared";
const project = join(
  root,
  prepared ? "workspace/project" : "session/workspace/project",
);
const read = (file) => JSON.parse(readFileSync(join(project, file), "utf8"));
const { identities } = read("deployment.json");
const { public: published } = read("profile.json");
const manifest = (name) =>
  JSON.parse(read("releases/" + name + ".json").manifest);
if (!manual)
  for (const side of ["buyer", "seller"]) {
    const firm = side + "_conveyancer";
    const analyst = side + "_analyst";
    for (const target of [analyst, side + "_model"]) {
      assert.deepEqual(
        Object.keys(identities).filter((name) =>
          identities[name].scopes.includes("invoke:" + target),
        ),
        prepared ? [] : [firm],
      );
      assert(!Object.values(published).some(([route]) => route === target));
    }
    if (prepared) {
      assert(!manifest("review").max_grants.includes("invoke:" + analyst));
      const worker = side + "_service";
      const group = read("profile.json").continuations.activated.find(
        (job) => job.runner === worker,
      );
      assert.equal(group.starts.length, 3);
      assert.equal(
        group.starts.filter((job) => job.evidence.submission).length,
        1,
      );
      const expected = group.starts.map((job) => {
        assert.equal(job.evidence.reader, firm);
        return (
          "workforce:read:" +
          createHash("sha256")
            .update(
              JSON.stringify([identities[firm].tenant, worker, firm, job.key]),
            )
            .digest("hex")
        );
      });
      assert.deepEqual(
        identities[firm].scopes
          .filter((s) => s.startsWith("workforce:read:"))
          .sort(),
        expected.sort(),
      );
      assert(!identities[worker].scopes.includes("fs:sql"));
      assert(
        !Object.values(published).some(
          ([route]) => route === "publication_open",
        ),
      );
      continue;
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
  const simulated =
    !manual && prepared && published["matter_portfolio.buyer_findings"];
  const restored =
    simulated && process.env.FASTGENTIC_ACTIVATION_STAGE === "resume";
  const tabs = {};
  const reviews = [];
  const browserDecisions = [];
  context.on("request", (r) => {
    if (["/presentation-action","/artifact-upload"].includes(new URL(r.url()).pathname)) browserDecisions.push(r.method());
    if (new URL(r.url()).pathname === "/invoke/matter_portfolio.review")
      reviews.push(r.postDataJSON());
  });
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
          join(
            root,
            prepared ? "credentials/website" : "session/workspace/invitations",
            name,
          ),
          "utf8",
        ).trim(),
      );
    await page.getByRole("button", { name: "Open workspace" }).click();
    await page.getByText("Case overview", { exact: true }).waitFor();
    await page.waitForLoadState("networkidle");
    // Older signed workspaces predate the session layout.
    if (
      simulated &&
      name === "buyer" &&
      (await page.locator(".live-session").count())
    )
      await checkSessionLayout(page);
    if (name.includes("_"))
      assert.equal(await page.locator(".live-queue li").count(), 9);
    if (restored) {
      assert.equal(
        await page.getByRole("button", { name: "Start simulation" }).count(),
        0,
      );
      continue;
    }
    const actions = page.getByRole("region", { name: "Your actions" });
    await actions
      .getByText("Memorandum of sale · Revision 2", { exact: true })
      .waitFor();
    assert.equal(
      await actions.getByText(/up to date|Revision 1.*Memorandum/i).count(),
      0,
    );
    assert.equal(
      await actions
        .getByText("Memorandum of sale · Revision 1", { exact: true })
        .count(),
      0,
    );
    assert.equal(reviews.length, 0);
    console.log(name, "ready");
  }
  const gallery = process.env.FASTGENTIC_TEST_HOME_GALLERY;
  if (
    gallery &&
    prepared &&
    process.env.FASTGENTIC_ACTIVATION_STAGE !== "resume"
  ) {
    const { captureHomes } = await import("./house-gallery.mjs");
    await captureHomes(tabs, gallery, manual ? "manual" : "assisted");
  }
  if (simulated) {
    const page = tabs.estate_agent;
    await page.bringToFront();
    const panel = page.getByRole("region", { name: "Synthetic participants" });
    const captures = process.env.FASTGENTIC_SIMULATION_CAPTURES || out;
    mkdirSync(captures, { recursive: true, mode: 0o700 });
    if (read("profile.json").rehearsal && !restored) {
      // Try to control the fresh rehearsal with a real, unprivileged
      // participant session. No credentials or response bodies in logs.
      const invite = readFileSync(join(root, "credentials/website/buyer"),"utf8").trim();
      const post = (path,token,data) => fetch(new URL(path,url), {
        method:"POST",redirect:"error",headers:{Authorization:"Bearer "+token,"Content-Type":"application/json"},
        body:JSON.stringify(data),signal:AbortSignal.timeout(10000)
      });
      const login=await post("/local-access-token",invite,{});
      assert.equal(login.status,200);
      const {access_token}=await login.json();
      for(const [request,status] of [
        [{op:"start",revision:0},403],
        [{op:"interactive",revision:0},403],
        [{op:"choose",choice:0,revision:0},403],
        [{op:"pause",revision:9},409],
        [{op:"join",actor:"estate_agent"},400],
        [{op:"join",index:1,receipt:"complete"},400],
      ]){
        const response=await post("/rehearsal",access_token,request);
        assert.equal(response.status,status);
        await response.body.cancel();
      }
      assert.equal((await post("/logout",access_token,{})).status,200);
      assert.equal((await post("/rehearsal",access_token,{op:"join"})).status,401);
      console.log("Rejected unauthorised, stale, forged and revoked rehearsal requests");
    }
    if (process.env.FASTGENTIC_TEST_CONFLICT === "1") {
      const { checkConflict } = await import("./house-conflict.mjs");
      await checkConflict({ panel, project, restored, out, reviews });
    } else if (restored) {
      const db = new DatabaseSync(join(project, "sql/business.sqlite"), {
        readOnly: true,
      });
      try {
        assert.equal(
          db
            .prepare(
              "SELECT count(*) n FROM completion_event WHERE case_id='CASE-01' AND event='registered'",
            )
            .get().n,
          1,
        );
        assert.equal(reviews.length, 0);
      } finally {
        db.close();
      }
    } else {
      await page.exposeFunction("observeStage", (stage) => {
        if (/^Working · [0-9]+ of [0-9]+$/.test(stage)) console.log(stage);
      });
      await panel.evaluate((root) => {
        let prior;
        new MutationObserver(() => {
          const stage = root.innerText.match(/Working · [0-9]+ of [0-9]+/)?.[0];
          if (stage && stage !== prior) void window.observeStage(stage);
          prior = stage;
        }).observe(root, {
          childList: true,
          characterData: true,
          subtree: true,
        });
      });
      for (const [actor, tab] of Object.entries(tabs)) {
        assert.equal(
          await tab.getByRole("button", { name: "Start simulation" }).count(),
          actor === "estate_agent" ? 1 : 0,
        );
      }
      await panel.screenshot({ path: join(captures, "simulation-ready.png") });
      const interactive =
        process.env.FASTGENTIC_TEST_INTERACTIVE !== "0" &&
        process.env.FASTGENTIC_TEST_SIMULATION_PAUSE !== "1" &&
        !!published["matter_portfolio.funding_instruction"];
      if (interactive) {
        for (const [capability, assignee] of Object.entries({
          funding_instruction: "buyer",
          fixture_reply: "buyer",
          fixture_instruction: "seller",
          fixture_revision: "seller",
        })) {
          for (const scope of ["invoke:", "deliver:"])
            assert.deepEqual(
              Object.keys(identities).filter((id) =>
                identities[id].scopes.includes(scope + capability),
              ),
              [assignee],
            );
        }
        const decide = async (actor, label) => {
          const prompt = tabs[actor].getByRole("region", {
            name: "Synthetic participants",
          });
          const button = prompt.getByRole("button", {
            name: label,
            exact: true,
          });
          // An exchange prompt follows several automated steps. Observe the
          // controller's five-minute limit, but fail on a stop or hold now.
          const stopped = prompt.getByText(
            /^(Simulation stopped|Sale on hold)$/,
          );
          await button.or(stopped).first().waitFor({ timeout: 300000 });
          assert.equal(
            await stopped.count(),
            0,
            "Sale stopped before " + label,
          );
          await prompt
            .getByText(/Fictional sale · Test signatures only/)
            .waitFor();
          for (const [other, tab] of Object.entries(tabs))
            if (actor !== other)
              assert.equal(
                await tab
                  .getByRole("region", { name: "Synthetic participants" })
                  .getByRole("button", { name: label, exact: true })
                  .count(),
                0,
              );
          if (label === "No repayment expected") {
            await prompt.getByText(/£102,000 savings/).waitFor();
            await prompt.getByText("Review evidence", { exact: true }).click();
            await prompt.getByText(/contribution statement says/).waitFor();
            for (const [name, tab] of Object.entries(tabs))
              if (name !== actor)
                assert.equal(
                  await tab
                    .getByRole("region", { name: "Synthetic participants" })
                    .getByText(/£102,000/)
                    .count(),
                  0,
                );
          }
          console.log("Assigned decision", actor, label);
          await prompt.screenshot({
            path: join(
              captures,
              "interactive-" +
                actor +
                "-" +
                label.replace(/[^a-zA-Z]/g, "") +
                ".png",
            ),
          });
          if (label === "Ask to keep the shed") {
            const buyer = tabs[actor];
            const original = buyer.viewportSize();
            await buyer.setViewportSize({ width: 390, height: 844 });
            await buyer
              .getByRole("button", { name: "Switch to dark mode" })
              .click();
            await prompt.screenshot({
              path: join(captures, "negotiation-mobile.png"),
            });
            assert(
              await buyer.evaluate(
                () => document.documentElement.scrollWidth <= innerWidth + 1,
              ),
            );
            await buyer
              .getByRole("button", { name: "Switch to light mode" })
              .click();
            await buyer.setViewportSize(original);
          }
          await button.click();
        };
        await decide("estate_agent", "Start interactive sale");
        await decide("buyer", "Offer £625,000");
        await decide("seller", "Accept £625,000");
        await decide("buyer", "No repayment expected");
        await decide("buyer", "Send contribution statement");
        await decide("seller", "Take the shed");
        await decide("buyer", "Ask to keep the shed");
        await decide("seller", "Leave the shed");
        await decide("seller", "Send fixtures confirmation");
        await decide("buyer", "Authorise exchange");
        await decide("seller", "Authorise exchange");
      } else {
        await panel.getByRole("button", { name: "Start simulation" }).click();
        await panel.getByText(/Working ·|Simulation stopped/).waitFor();
      }
      await panel.screenshot({ path: join(captures, "simulation-active.png") });
      if (process.env.FASTGENTIC_TEST_SIMULATION_PAUSE === "1") {
        await panel.getByText("Working · 2 of 21", { exact: true }).waitFor();
        await panel.getByRole("button", { name: "Pause automation" }).click();
        const resume = panel.getByRole("button", { name: "Resume automation" });
        await resume.waitFor({ timeout: 240000 });
        const snapshot = await panel.innerText();
        await page.waitForTimeout(1200);
        assert.equal(await panel.innerText(), snapshot);
        await resume.click();
        console.log("Resumed at a verified step boundary");
      }
      await panel
        .getByText(/Simulation complete|Simulation stopped/)
        .waitFor({ timeout: 480000 });
      const latest = await panel.innerText();
      console.log("Synthetic sale", latest.slice(0, 500));
      assert(latest.includes("Simulation complete"));
      assert(latest.includes("Simulated registration recorded"));
      // The separate journal audit requires exactly one signed execution
      // per assignee, including both reviews.
      if(read("profile.json").rehearsal) {
        assert.deepEqual(browserDecisions,[]);
        assert.equal(reviews.length,0);
      } else assert.equal(reviews.length,2);
      for (const tab of Object.values(tabs))
        await tab.getByText("Simulation complete", { exact: true }).waitFor();
      await page.addScriptTag({
        path: new URL("../node_modules/axe-core/axe.min.js", import.meta.url)
          .pathname,
      });
      for (const [width, height] of [
        [1440, 990],
        [390, 844],
      ]) {
        await page.setViewportSize({ width, height });
        for (const theme of ["light", "dark"]) {
          const toggle = page.getByRole("button", {
            name: "Switch to " + theme + " mode",
          });
          if (await toggle.count()) await toggle.click();
          await panel.screenshot({
            path: join(captures, "simulation-" + width + "-" + theme + ".png"),
          });
          assert(
            await page.evaluate(
              () => document.documentElement.scrollWidth <= innerWidth + 1,
            ),
          );
          const issues = await panel.evaluate(async (root) =>
            (
              await window.axe.run(root, {
                runOnly: {
                  type: "tag",
                  values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"],
                },
              })
            ).violations.map((v) => v.id),
          );
          assert.deepEqual(issues, []);
        }
      }
    }
  }
  if (!simulated && !manual && prepared) {
    const jobs = read("profile.json").continuations?.activated;
    assert.deepEqual(
      jobs?.map((job) => job.runner),
      ["buyer_service", "seller_service"],
    );
    const controller = tabs.estate_agent;
    await controller.bringToFront();
    const control = (name) =>
      controller.getByRole("button", { name, exact: true });
    const stage = process.env.FASTGENTIC_ACTIVATION_STAGE;
    const checkpoint = join(root, "activation-checkpoint.json");
    const resuming = stage === "resume";
    await control(
      resuming ? "Resume automation" : "Start automation",
    ).waitFor();
    for (const page of Object.values(tabs)) {
      if (page !== controller)
        assert.equal(
          await page
            .getByRole("button", { name: /^(Start|Pause|Resume) automation$/ })
            .count(),
          0,
        );
    }

    const business = new DatabaseSync(join(project, "sql/business.sqlite"), {
      readOnly: true,
    });
    try {
      const decisions = () =>
        business
          .prepare(
            "SELECT * FROM matter_document_review_current ORDER BY case_id,actor,document_id,revision",
          )
          .all();
      const before = decisions();
      const rows = async (findings = false) => {
        // A WASI writer can hold a rollback journal. Never recover it from
        // the browser process. Retry only the read on a fresh connection.
        for (let attempt = 0; ; attempt++) {
          const db = new DatabaseSync(
            join(
              project,
              findings ? "workforce/workforce.db" : "state/executions.sqlite",
            ),
            { readOnly: true },
          );
          try {
            return db
              .prepare(
                findings
                  ? "SELECT actor,json_extract(reply,'$.execution') id FROM review_receipt WHERE request_id LIKE 'finding:%' ORDER BY actor,id"
                  : `SELECT id,status,json_extract(record,'$.actor') actor,
        json_extract(record,'$.route') route FROM executions
        WHERE json_extract(record,'$.route') IN ('buyer_intake','seller_intake') ORDER BY actor,id`,
              )
              .all();
          } catch (error) {
            if (attempt >= 50 || ![5, 776].includes(error.errcode)) throw error;
          } finally {
            db.close();
          }
          await controller.waitForTimeout(100);
        }
      };
      if (resuming) {
        const saved = JSON.parse(readFileSync(checkpoint, "utf8"));
        assert.equal(
          JSON.stringify({ completed: await rows(), before }),
          JSON.stringify(saved),
        );
      } else {
        assert.equal((await rows()).length, 0);
        await control("Start automation").click();
        await control("Pause automation").waitFor();
        const deadline = Date.now() + 240000;
        while (Date.now() < deadline) {
          const current = await rows();
          assert(current.length <= 4);
          assert(!current.some((r) => /failed|cancelled/i.test(r.status)));
          if (
            current.length === 4 &&
            current.every((r) => r.status === "Completed") &&
            (await rows(true)).length === 4
          )
            break;
          await controller.waitForTimeout(500);
        }
      }
      const completed = await rows();
      assert.deepEqual(
        completed.map((r) => [r.actor, r.route, r.status]),
        ["buyer", "buyer", "seller", "seller"].map((side) => [
          side + "_service",
          side + "_intake",
          "Completed",
        ]),
      );
      assert.deepEqual(
        (await rows(true)).map((r) => [r.actor, r.id]),
        completed.map((r) => [r.actor, r.id]),
      );
      if (!resuming) await control("Pause automation").click();
      await control("Resume automation").waitFor();
      assert.deepEqual(decisions(), before);
      const { assets } = JSON.parse(
        readFileSync(join(root, "website-launch.json"), "utf8"),
      );
      const upload = async (person, filename) => {
        const page = tabs[person];
        await page.bringToFront();
        const section = page.getByRole("region", { name: "Your actions" });
        await section
          .locator("input[type=file]")
          .setInputFiles(join(assets, "samples", filename));
        const response = page.waitForResponse(
          (r) => new URL(r.url()).pathname === "/artifact-upload",
        );
        await section
          .getByRole("button", { name: "Upload document", exact: true })
          .click();
        assert.equal((await response).status(), 200);
        console.log("Recorded submission", person);
      };
      const checkPickup = async (count) => {
        const deadline = Date.now() + 120000;
        while (Date.now() < deadline) {
          const current = await rows();
          assert(
            current.length <= count &&
              !current.some((r) => /failed|cancelled/i.test(r.status)),
          );
          const findings = await rows(true);
          if (current.length === count && findings.length === count) {
            assert.deepEqual(
              current.map((r) => r.actor),
              [
                "buyer_service",
                "buyer_service",
                "buyer_service",
                "seller_service",
                "seller_service",
                "seller_service",
              ].slice(0, count),
            );
            assert.deepEqual(
              current.map((r) => [r.actor, r.id, r.status]),
              findings.map((r) => [r.actor, r.id, "Completed"]),
            );
            for (const prior of completed)
              assert(current.some((r) => r.id === prior.id));
            return;
          }
          await controller.waitForTimeout(400);
        }
        assert.fail("Missing automatic submission analysis");
      };
      if (!resuming) {
        await upload("buyer", "Buyer-contribution.pmd");
        await controller.waitForTimeout(1200);
        assert.deepEqual(await rows(), completed);
      }
      if (stage === "pause") {
        writeFileSync(checkpoint, JSON.stringify({ completed, before }), {
          flag: "wx",
          mode: 0o600,
        });
        console.log("Paused before gateway restart", completed.length);
      } else {
        await control("Resume automation").click();
        await control("Pause automation").waitFor();
        await checkPickup(5);
        await upload("seller", "Seller-fixtures.pmd");
        await checkPickup(6);
        console.log("Verified queued and live submission findings");
      }
      assert.deepEqual(decisions(), before);
    } finally {
      business.close();
    }
  }
  const reviewsToConfirm = simulated
    ? []
    : [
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
      ];
  if (
    !manual &&
    prepared &&
    process.env.FASTGENTIC_ACTIVATION_STAGE === "pause"
  )
    reviewsToConfirm.length = 0;
  let confirmed = 0;
  for (const [side, doc, privateTitle, expected] of reviewsToConfirm) {
    const page = tabs[side + "_conveyancer"];
    await page.bringToFront();
    const button = (name) => page.getByRole("button", { name });
    await button(doc).waitFor();
    assert.equal(await button(privateTitle).count(), 0);
    assert.equal(
      await tabs.estate_agent.getByRole("button", { name: doc }).count(),
      0,
    );
    const actions = page.getByRole("region", { name: "Your actions" });
    const item = actions.locator(".fg-next-item").filter({ hasText: doc });
    const open = item.getByRole("button", {
      name: "Review document",
      exact: true,
    });
    await open.waitFor();
    assert.equal(await actions.getByText(new RegExp(privateTitle)).count(), 0);
    assert.equal(
      await tabs.estate_agent
        .getByRole("region", { name: "Your actions" })
        .getByText(new RegExp(doc))
        .count(),
      0,
    );
    const before = reviews.length;
    await page.setViewportSize({ width: 1440, height: 990 });
    await open.scrollIntoViewIfNeeded();
    await page.screenshot({
      path: join(out, side + "-case.png"),
      fullPage: true,
    });
    await page.setViewportSize({ width: 390, height: 844 });
    await open.scrollIntoViewIfNeeded();
    assert(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth + 1,
      ),
    );
    await page.screenshot({
      path: join(out, side + "-case-phone.png"),
      fullPage: true,
    });
    await page.setViewportSize({ width: 1440, height: 990 });
    if (side === "buyer") {
      await button(doc).click();
      await button("Back to case").waitFor();
      await page
        .getByRole("heading", { name: new RegExp(doc) })
        .first()
        .waitFor();
      assert.equal(await button(/Review document|Open review task/).count(), 0);
      await button("Back to case").click();
      await open.waitFor();
    }
    assert.equal(reviews.length, before);
    const start = Date.now();
    const response = page.waitForResponse("**/invoke/matter_portfolio.review");
    await open.click();
    assert.equal((await response).status(), 200);
    const finding = button(
      manual ? "Record document review" : /AI found|AI inconclusive/,
    );
    await finding.waitFor();
    const text = await finding.innerText();
    console.log(side, text, Date.now() - start, "ms");
    assert.equal(reviews.length, before + 1);
    assert(
      manual || text.includes(expected) || text.includes("AI inconclusive"),
    );
    if (!manual)
      assert.equal(await button("Record document review").count(), 0);
    for (const width of [1440, 390]) {
      await page.setViewportSize({
        width,
        height: width === 1440 ? 990 : 844,
      });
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
    if (manual || text.includes(expected)) {
      await finding.click();
      await page
        .getByRole("status")
        .filter({ hasText: /^Complete$/ })
        .waitFor();
      assert.equal(await finding.count(), 0);
      assert.equal(await page.getByText("Awaiting your action").count(), 0);
      assert.equal(reviewed(), 1);
      await button("Back to case").click();
      await actions
        .getByText("Memorandum of sale · Revision 2", { exact: true })
        .waitFor();
      assert.equal(await item.count(), 0);
      assert.equal(reviews.length, before + 1);
      confirmed++;
      console.log(side, "human confirmation recorded, case action removed");
    }
  }
  // Only the disposable installed sale uses this fixture. Never continue
  // an inconclusive review or turn a worker finding into party consent.
  if (prepared && reviewsToConfirm.length) {
    assert.equal(confirmed, 2, "Both document reviews must be confirmed");
    const db = new DatabaseSync(join(project, "sql/business.sqlite"), {
      readOnly: true,
    });
    try {
      const audit = () =>
        db
          .prepare(
            "SELECT actor,perspective,decision,price_pence FROM matter_offer_decision WHERE tenant='local' AND case_id='CASE-01' AND revision=2 ORDER BY rowid",
          )
          .all()
          .map((r) => [r.actor, r.perspective, r.decision, r.price_pence]);
      const accepted = () =>
        db
          .prepare(
            "SELECT count(*) AS n FROM case_event WHERE case_id='CASE-01' AND revision=2 AND event='offer_accepted' AND price_pence=62500000",
          )
          .get().n;
      const expected = [];
      assert.deepEqual(audit(), expected);
      assert.equal(accepted(), 0);
      for (const role of ["buyer", "seller"]) {
        const page = tabs[role];
        await page.bringToFront();
        const button = (name) =>
          page.getByRole("button", { name, exact: true });
        const offer = await offeredAction(page, "Review revised offer");
        await offer.click();
        await page
          .getByText("Revised offer · £625,000.00 · Revision 2", {
            exact: true,
          })
          .waitFor();
        await button("Decline revised offer").waitFor();
        await button("Accept revised offer").click();
        await page
          .getByText(
            role === "buyer" ? "Acceptance recorded" : "Both parties accepted",
            { exact: true },
          )
          .waitFor();
        expected.push([role, role, "accept_price", 62500000]);
        assert.deepEqual(audit(), expected);
        assert.equal(accepted(), role === "buyer" ? 0 : 1);
        console.log(role, "accepted revised offer in assigned session");
      }
    } finally {
      db.close();
    }
  }
} finally {
  await browser.close();
}

finishBrowserCheck();

async function checkSessionLayout(page) {
  const original = page.viewportSize();
  try {
    for (const width of [1366, 390]) {
      await page.setViewportSize({ width, height: 800 });
      await page.locator(".live-session").waitFor();
      const layout = await page.evaluate(() => {
        const summary = document.querySelector(".live-session");
        const transcript = document.querySelector(".transcript");
        const style = getComputedStyle(summary);
        window.scrollTo(0, document.documentElement.scrollHeight);
        return {
          gutter: Math.min(
            parseFloat(style.paddingLeft),
            parseFloat(style.paddingRight),
          ),
          overflow: document.documentElement.scrollWidth - innerWidth,
          height: transcript.clientHeight,
          clipped: transcript.scrollHeight - transcript.clientHeight,
          bottom: transcript.getBoundingClientRect().bottom - innerHeight,
        };
      });
      assert(
        layout.gutter >= 16 && layout.overflow <= 0,
        JSON.stringify(layout),
      );
      assert(
        layout.height > 0 && layout.clipped <= 1 && layout.bottom <= 1,
        JSON.stringify(layout),
      );
    }
  } finally {
    if (original) await page.setViewportSize(original);
    await page.evaluate(() => window.scrollTo(0, 0));
  }
}
