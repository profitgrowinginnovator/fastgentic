// Keep the five sale sessions open while the buyer hands evidence to their firm.
import { refreshCase } from "./browser-session.mjs";
import assert from "node:assert/strict";
import { readFileSync, renameSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";

export async function checkVisitorIntake(
  browser,
  urls,
  work,
  phase = "--intake",
  controls = {},
) {
  const pages = new Map();
  const addresses = new Map(urls);
  const contexts = new Map();
  const button = (page, name) =>
    page.getByRole("button", { name, exact: true });
  const credential = (folder, role) =>
    readFileSync(join(work, folder, "credentials", role), "utf8");
  async function login(role, folder, label) {
    const page = await contexts.get(role).newPage();
    page.setDefaultTimeout(150000);
    await page.goto(addresses.get(label));
    await page.getByLabel("Role credential").fill(credential(folder, role));
    await button(page, "Open workspace").click();
    await button(page, "Sign out").waitFor();
    return page;
  }
  for (const role of [
    "estate_agent",
    "buyer",
    "seller",
    "buyer_firm",
    "seller_firm",
  ]) {
    contexts.set(role, await browser.newContext());
    pages.set(role, await login(role, "sale", "Sale and dates"));
  }
  async function reviewCase() {
    const { checkLegalReview } = await import("./legal-browser-check.mjs");
    const legal = join(work, "legal"),
      seller = join(work, "seller");
    const existing = new Set(browser.contexts());
    const { services } = await import("../../services.mjs");
    const { startLegalModel } = await import("../buyerlegal/model.mjs");
    const model = services();
    try {
      await startLegalModel(model);
      await checkLegalReview(
        legal,
        addresses.get("Contract review"),
        browser,
        "--case-review",
        contexts.get("buyer_firm"),
        { ...controls, recoverWaiting: phase === "--resume-legal" },
      );
    } finally {
      await model.close();
      await Promise.all(
        browser
          .contexts()
          .filter((ctx) => !existing.has(ctx))
          .map((ctx) => ctx.close()),
      );
    }
    await inspectSellerQuestions(
      seller,
      addresses,
      contexts,
      browser,
      controls,
    );
  }
  if (phase === "--resume-legal") {
    await reviewCase();
    for (const page of pages.values()) await refreshCase(page);
    const lawyer = await login("buyer_firm", "funding", "Funding and gifts");
    await checkVisitorNegotiation(
      work,
      pages,
      lawyer,
      await login("estate_agent", "portfolio", "Estate portfolio"),
    );
    return;
  }
  if (phase === "--resume-reviewed") {
    await inspectSellerQuestions(
      join(work, "seller"),
      addresses,
      contexts,
      browser,
    );
  }
  if (["--resume-negotiation", "--resume-reviewed"].includes(phase)) {
    for (const page of pages.values()) {
      await button(page, "Refresh case").click();
      await page.getByText("£625,000.00", { exact: true }).waitFor();
    }
    const lawyer = await login("buyer_firm", "funding", "Funding and gifts");
    await checkVisitorNegotiation(
      work,
      pages,
      lawyer,
      await login("estate_agent", "portfolio", "Estate portfolio"),
    );
    return;
  }
  const ledger = new DatabaseSync(
    join(work, "sale/coordinator/sql/business.sqlite"),
    { readOnly: true },
  );
  let intake;
  try {
    intake = ledger
      .prepare("SELECT price_pence FROM sale WHERE case_id=?")
      .get("FG-CONV-001");
    if (intake) assert.equal(intake.price_pence, 62500000);
  } finally {
    ledger.close();
  }
  if (!intake)
    await button(pages.get("estate_agent"), "Record accepted offer").click();
  for (const [role, page] of pages) {
    await refreshCase(page);
    await page.getByText("£625,000.00", { exact: true }).waitFor();
    if (role === "buyer" || role === "seller")
      await page.getByLabel("Earliest available case day").waitFor();
    console.log(
      role,
      "opened the shared sale",
      await page.locator("main code").innerText(),
    );
  }
  if (phase === "--tour") return;
  for (const [role, earliest, latest] of [
    ["buyer", 30, 32],
    ["seller", 32, 35],
  ]) {
    const page = pages.get(role);
    await page.getByLabel("Earliest available case day").fill(String(earliest));
    await page.getByLabel("Latest available case day").fill(String(latest));
    await page
      .getByLabel("Client instruction key")
      .setInputFiles(join(work, "sale/credentials", role + ".pk8"));
    await button(page, "Sign client instructions").click();
    const pending = page.waitForEvent("download");
    await page
      .getByRole("link", { name: "Download signed instructions" })
      .click();
    const file = await pending;
    assert.equal(file.suggestedFilename(), role + "-instruction.json");
    const dest = join(work, "instructions", file.suggestedFilename());
    await file.saveAs(dest + ".pending");
    renameSync(dest + ".pending", dest);
  }
  const buyer = await login("buyer", "funding", "Funding and gifts");
  const lawyer = await login("buyer_firm", "funding", "Funding and gifts");
  // The lawyer login changes the foreground page. Keep the active participant's
  // read foregrounded, as refreshCase does for the five sale participants.
  await buyer.bringToFront();
  const fundingReadStarted = Date.now();
  const observeFundingRead = async (response) => {
    const path = new URL(response.url()).pathname;
    if (!path.startsWith("/invoke/buyerfunding.") && !path.startsWith("/resume/"))
      return;
    const execution = await response.json().catch(() => null);
    console.log(JSON.stringify({
      event: "intake-funding-read-returned",
      http_status: response.status(),
      duration_ms: Date.now() - fundingReadStarted,
      status: typeof execution?.status === "string" && /^[a-z-]{1,40}$/.test(execution.status) ? execution.status : null,
      failure: typeof execution?.failure === "string" && /^[a-z-]{1,40}$/.test(execution.failure) ? execution.failure : null,
    }));
  };
  buyer.on("response", observeFundingRead);
  try {
    const firstRead = buyer.waitForResponse(response =>
      response.request().method() === "POST" &&
      ["/invoke/buyerfunding.current_funding_offer", "/invoke/buyerfunding.settlement_calculate"].includes(new URL(response.url()).pathname),
    );
    await button(buyer, "Read accepted offer").click();
    const firstResponse = await firstRead;
    assert.equal(firstResponse.status(), 200, "The accepted funding offer request was rejected");
    await buyer.waitForFunction(() => {
      const button = [...document.querySelectorAll("button")].find(button => button.textContent.trim() === "Read accepted offer");
      return button && !button.disabled;
    });
    assert.equal(await buyer.getByRole("alert").count(), 0, "The accepted funding offer read failed before gift upload");
    await buyer.getByLabel("Fictional gift declaration").waitFor();
  } finally {
    buyer.off("response", observeFundingRead);
  }
  await buyer
    .getByLabel("Fictional gift declaration")
    .setInputFiles(
      fileURLToPath(new URL("../knowledge/documents/gift.md", import.meta.url)),
    );
  await button(buyer, "Submit gift evidence").click();
  const upload = await buyer
    .getByRole("region", { name: "Gifted deposit evidence" })
    .locator("samp")
    .innerText();
  await lawyer.bringToFront();
  const [inbox] = await Promise.all([
    lawyer.waitForResponse(response =>
      new URL(response.url()).pathname === "/workforce/review" &&
      response.request().method() === "POST",
    ),
    button(lawyer, "Refresh gift inbox").click(),
  ]);
  assert.equal(inbox.status(), 200, "Gift inbox request failed");
  const { tasks } = await inbox.json();
  assert.ok(Array.isArray(tasks), "Gift inbox response lacks tasks");
  assert.ok(tasks.some(task => task.revision === 0), "Gift inbox has no claimable review");
  await button(lawyer, "Claim declaration review").click();
  await lawyer
    .getByText("Claimed review · revision 1", { exact: true })
    .waitFor();
  const task = await lawyer.locator("samp").innerText();
  const rejected = await contexts
    .get("seller")
    .request.post(addresses.get("Funding and gifts") + "/local-access-token", {
      headers: { Authorization: "Bearer " + credential("sale", "seller") },
      data: {},
      timeout: 30000,
    });
  assert.equal(rejected.status(), 401);
  const db = new DatabaseSync(
    join(work, "funding/buyerfunding/state/executions.sqlite"),
    { readOnly: true },
  );
  try {
    const result = JSON.parse(
      db.prepare("SELECT record FROM executions WHERE id=?").get(upload).record,
    );
    assert.equal(result.route, "upload_gift");
    assert.equal(result.status, "completed");
    assert.equal(JSON.parse(result.output_json).task, task);
  } finally {
    db.close();
  }
  const sale = new DatabaseSync(
    join(work, "sale/coordinator/sql/business.sqlite"),
    { readOnly: true },
  );
  try {
    const query = sale.prepare(
      "SELECT role,earliest,latest FROM participant WHERE case_id=? ORDER BY role",
    );
    const deadline = Date.now() + 120000;
    let rows;
    do {
      rows = query.all("FG-CONV-001");
      if (rows.length === 2) break;
      await delay(500);
    } while (Date.now() < deadline);
    assert.deepEqual(
      rows.map((row) => [row.role, row.earliest, row.latest]),
      [
        ["buyer", 30, 32],
        ["seller", 32, 35],
      ],
    );
    console.log(
      "Both independently downloaded client instructions delivered by the visitor launcher.",
    );
  } finally {
    sale.close();
  }
  console.log(
    "Private gift execution",
    upload,
    "produced the claimed task",
    task,
    "and seller access was rejected.",
  );
  if (phase === "--case-review") await reviewCase();
  if (["--negotiation", "--case-review"].includes(phase))
    await checkVisitorNegotiation(
      work,
      pages,
      lawyer,
      await login("estate_agent", "portfolio", "Estate portfolio"),
    );
}

// Observe the real relay before each client acts. Both signatures are made in the original sale sessions.
async function inspectSellerQuestions(
  seller,
  addresses,
  contexts,
  browser,
  controls = {},
) {
  const { checkSellerEnquiry } = await import("./seller-browser-check.mjs");
  const inbox = new DatabaseSync(
    join(seller, "sellerfirm/sql/business.sqlite"),
    { readOnly: true },
  );
  try {
    const query = inbox.prepare(
      "SELECT subject,review_task,status FROM question WHERE case_id=? ORDER BY subject",
    );
    const end = Date.now() + 240000;
    let rows;
    do {
      rows = query.all("FG-CONV-001");
      if (rows.length === 2) break;
      await delay(500);
    } while (Date.now() < end);
    assert.deepEqual(
      rows.map((r) => [r.subject, r.status]),
      [
        ["covenant-consent", "open"],
        ["extension-certificate", "open"],
      ],
    );
    assert.equal(rows[0].review_task, rows[1].review_task);
    if (controls.restart) {
      const before = inbox
        .prepare("SELECT * FROM question WHERE case_id=? ORDER BY subject")
        .all("FG-CONV-001");
      const receipt = await controls.restart("seller");
      assert.notEqual(receipt.pid_before, receipt.pid_after);
      assert.deepEqual(
        inbox
          .prepare("SELECT * FROM question WHERE case_id=? ORDER BY subject")
          .all("FG-CONV-001"),
        before,
      );
      console.log(
        JSON.stringify({
          event: "seller-evidence-wait-restart",
          ...receipt,
          review_task: rows[0].review_task,
          questions: rows.length,
          records_unchanged: true,
          scope:
            "owned gateway at pending seller evidence; no persisted WASM stack",
        }),
      );
    }
  } finally {
    inbox.close();
  }
  // Check the covenant before closing the extension so subject isolation is observable.
  await checkSellerEnquiry(
    seller,
    addresses.get("Seller enquiries"),
    browser,
    "--covenant",
    contexts,
  );
  await checkSellerEnquiry(
    seller,
    addresses.get("Seller enquiries"),
    browser,
    "--extension",
    contexts,
  );
}

async function checkVisitorNegotiation(work, pages, lawyer, estate) {
  const db = new DatabaseSync(
    join(work, "sale/coordinator/sql/business.sqlite"),
    { readOnly: true },
  );
  async function waitForRow(statement, ...args) {
    const query = db.prepare(statement);
    const until = Date.now() + 240000;
    do {
      const row = query.get(...args);
      if (row) return row;
      await delay(500);
    } while (Date.now() < until);
    throw Error("Timed out waiting for signed price agreement: " + statement);
  }
  const button = (page, name) =>
    page.getByRole("button", { name, exact: true });
  try {
    assert.equal(
      db
        .prepare("SELECT count(*) n FROM participant WHERE case_id=?")
        .get("FG-CONV-001").n,
      2,
    );
    const alreadyProposed = db
      .prepare(
        "SELECT 1 FROM offer WHERE case_id=? AND revision=2 AND price_pence=61500000",
      )
      .get("FG-CONV-001");
    if (!alreadyProposed) {
      await button(lawyer, "Read accepted offer").click();
      await lawyer
        .getByText("Private buyer-firm clearance", { exact: true })
        .waitFor();
      await lawyer.getByLabel("Proposed price in pounds").fill("615000.00");
      await button(lawyer, "Submit survey proposal").click();
      await lawyer
        .getByText("requires_confirmation", { exact: true })
        .waitFor();
    }
    const circulate = button(estate, "Check survey proposal");
    const profile = JSON.parse(
      readFileSync(join(work, "portfolio/estatefirm/deployment.json"), "utf8"),
    );
    if (profile.routes.circulate_survey_offer) {
      await circulate.waitFor();
      await waitForRow(
        "SELECT 1 FROM offer WHERE status='proposed' AND price_pence=?",
        61500000,
      );
      const estateStore = new DatabaseSync(
        join(work, "portfolio/estatefirm/sql/business.sqlite"),
        { readOnly: true },
      );
      let circulated;
      try {
        const deadline = Date.now() + 180000;
        while (
          !estateStore
            .prepare(
              "SELECT 1 FROM offer WHERE case_id=? AND revision=2 AND status='proposed'",
            )
            .get("FG-CONV-001")
        ) {
          if (Date.now() > deadline)
            throw Error("Timed out waiting for estate offer delivery");
          await delay(500);
        }
        circulated = estateStore
          .prepare(
            "SELECT 1 FROM offer_circulation WHERE case_id=? AND revision=2 AND price_pence=61500000",
          )
          .get("FG-CONV-001");
      } finally {
        estateStore.close();
      }
      if (!circulated) {
        await circulate.click();
        await button(estate, "Request both client decisions").click();
        await estate.getByText(/Client decisions requested · (?:local|resident)-/).waitFor();
      }
    }
    let execution;
    for (const role of ["buyer", "seller"]) {
      const request = await waitForRow(
        "SELECT execution FROM offer_request WHERE role=? AND case_id=? AND offer_revision=2 AND closed=0",
        role,
        "FG-CONV-001",
      );
      if (execution) assert.equal(request.execution, execution);
      execution = request.execution;
      const page = pages.get(role);
      await button(page, "Check proposed price").click();
      const comparison = page.getByRole("region", {
        name: "Compare offer terms",
      });
      await comparison.getByText("£615,000.00", { exact: true }).waitFor();
      assert.deepEqual(await comparison.locator("dd").allTextContents(), [
        "£625,000.00",
        "£615,000.00",
      ]);
      await page
        .getByLabel("Personal signing key")
        .setInputFiles(join(work, "sale/credentials", role + ".pk8"));
      await button(page, "Sign acceptance").click();
      await page.getByText(/Signed instruction queued/).waitFor();
    }
    await waitForRow(
      "SELECT 1 FROM offer WHERE case_id=? AND revision=2 AND status='accepted' AND price_pence=61500000",
      "FG-CONV-001",
    );
    assert.equal(
      db
        .prepare(
          "SELECT count(*) n FROM case_event WHERE case_id=? AND event='offer_accepted'",
        )
        .get("FG-CONV-001").n,
      1,
    );
    console.log(
      "The five-role visitor negotiated revision 2 at £615,000 with two signatures on",
      execution,
    );
  } finally {
    db.close();
  }
}
