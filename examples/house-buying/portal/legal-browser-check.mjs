import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";
import assert from "node:assert/strict";
import { mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { withGateway } from "./browser-session.mjs";
import { services } from "../../services.mjs";
import { startLegalModel } from "../buyerlegal/model.mjs";
export async function checkLegalReview(
  dir,
  url,
  browser,
  mode,
  existingContext,
  controls = {},
) {
  const shots = join(dir, "screenshots");
  mkdirSync(shots, { recursive: true });
  const publicBundle = await fetch(url + "/app.js", {
    signal: AbortSignal.timeout(10000),
  });
  assert.equal(publicBundle.status, 200);
  const js = await publicBundle.text();
  const editor = JSON.parse(
    readFileSync(
      new URL("../buyerlegal/documents/editor.json", import.meta.url),
    ),
  );
  for (const value of [
    editor.original,
    editor.reviewed,
    editor.inserted,
    editor.deleted,
  ])
    assert.ok(
      !js.includes(value),
      "Public bundle contains private editor evidence",
    );
  const errors = [];
  async function login(file) {
    const ctx = await browser.newContext();
    const page = await ctx.newPage();
    // The native gateway bounds operations at 180 seconds and the SDK at 190.
    // Let those report their actual result before a browser locator times out.
    page.setDefaultTimeout(210000);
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
    reviewer = await login("credentials/reviewer"),
    peer = await login("credentials/peer");
  const click = async (page, name) => {
    await page.bringToFront();
    await page.getByRole("button", { name, exact: true }).click();
  };
  assert.equal(
    await reviewer
      .getByRole("button", { name: "Open contract review" })
      .count(),
    0,
  );
  const originalPath = fileURLToPath(
    new URL("../buyerlegal/documents/original.docx", import.meta.url),
  );
  let restored = false;
  if (controls.recoverWaiting) {
    const db = new DatabaseSync(
      join(dir, "buyerlegal/.fastgentic/fixture/state/executions.sqlite"),
      { readOnly: true },
    );
    try {
      const pending = db
        .prepare(
          "SELECT record FROM executions WHERE json_extract(record,'$.route')='review' AND json_extract(record,'$.status')='waiting'",
        )
        .all();
      assert.equal(
        pending.length,
        1,
        "Resume requires exactly one retained waiting review",
      );
      const saved = JSON.parse(pending[0].record);
      await operator.evaluate(
        (value) =>
          sessionStorage.setItem(
            "fastgentic.buyerlegal.waiting.v1",
            JSON.stringify(value),
          ),
        {
          execution: saved.id,
          revision: saved.revision,
          original: JSON.parse(saved.input_json).original,
        },
      );
    } finally {
      db.close();
    }
    await operator.reload();
    await operator
      .getByLabel("Role credential")
      .fill(readFileSync(join(dir, "operator.token"), "utf8"));
    await click(operator, "Open workspace");
    await operator.locator("code").waitFor();
    restored = true;
  }
  if (!restored) {
    await operator.bringToFront();
    await operator
      .getByLabel("Original contract DOCX")
      .setInputFiles(originalPath);
    const response = operator.waitForResponse(
      (response) => new URL(response.url()).pathname === "/invoke/buyerlegal.review",
      { timeout: 195000 },
    );
    const started = Date.now();
    let dispatched = false;
    const observeRequest = (request) => {
      if (request.method() === "POST" && new URL(request.url()).pathname === "/invoke/buyerlegal.review") {
        dispatched = true;
        console.log(JSON.stringify({event:"contract-review-request-started",duration_ms:Date.now()-started}));
      }
    };
    operator.on("request", observeRequest);
    let offered;
    try {
      [offered] = await Promise.all([response, click(operator, "Open contract review")]);
    } catch (cause) {
      // Inspect only safe execution enums. Never print input/output documents,
      // credentials or raw gateway logs, and never retry an uncertain review.
      let states = null;
      try {
        const db = new DatabaseSync(join(dir,"buyerlegal/.fastgentic/fixture/state/executions.sqlite"),{readOnly:true});
        try {
          const safe = value => typeof value === "string" && /^[a-z-]{1,40}$/.test(value) ? value : null;
          states = db.prepare("SELECT json_extract(record,'$.status') status,json_extract(record,'$.failure') failure FROM executions WHERE json_extract(record,'$.route')='review' LIMIT 4").all().map(row=>({status:safe(row.status),failure:safe(row.failure)}));
        } finally {db.close();}
      } catch { /* Preserve the original bounded browser failure. */ }
      console.log(JSON.stringify({event:"contract-review-response-missing",dispatched,duration_ms:Date.now()-started,states}));
      throw cause;
    } finally {
      operator.off("request",observeRequest);
    }
    const receipt = await offered.json();
    console.log(JSON.stringify({event: "contract-review-offered", http_status: offered.status(),
      status: receipt.status, failure: receipt.failure, duration_ms: Date.now() - started}));
    assert.equal(offered.status(), 200, "Contract review gateway rejected the operation");
    assert.equal(receipt.status, "waiting", "Contract review did not wait: " +
      JSON.stringify({status: receipt.status, failure: receipt.failure}));
    assert.equal(receipt.failure, null, "An uncertain effect must not become a review task");
    assert.equal(receipt.subscription, "review-FG-CONV-001");
  }
  const task = await operator.locator("code").innerText();
  await click(reviewer, "Refresh contract inbox");
  assert.equal(await reviewer.locator("samp").innerText(), task);
  const original = readFileSync(
    new URL("../buyerlegal/documents/original.docx", import.meta.url),
  );
  const digest = JSON.parse(
    readFileSync(
      new URL("../buyerlegal/documents/editor.json", import.meta.url),
    ),
  ).original;
  const post = async (path, key, data) => {
    try {
      return await fetch(url + path, {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Authorization: "Bearer " + key,
        },
        body: JSON.stringify(data),
        signal: AbortSignal.timeout(90000),
      });
    } catch (cause) {
      throw new Error("Legal gateway request failed at " + path, { cause });
    }
  };
  if (controls.restart) {
    const storePath = join(
      dir,
      "buyerlegal/.fastgentic/fixture/state/executions.sqlite",
    );
    const readState = () => {
      const db = new DatabaseSync(storePath, { readOnly: true });
      try {
        return JSON.parse(
          db.prepare("SELECT record FROM executions WHERE id=?").get(task)
            .record,
        );
      } finally {
        db.close();
      }
    };
    const before = readState(),
      oldToken = readFileSync(join(dir, "operator.token"), "utf8");
    assert.equal(before.status, "waiting");
    const restart = await controls.restart("legal");
    assert.notEqual(restart.pid_before, restart.pid_after);
    const after = readState();
    assert.deepEqual(
      [
        after.id,
        after.status,
        after.revision,
        after.application_digest,
        JSON.parse(after.input_json).original,
      ],
      [
        before.id,
        before.status,
        before.revision,
        before.application_digest,
        JSON.parse(before.input_json).original,
      ],
    );
    assert.equal((await post("/whoami", oldToken, {})).status, 401);
    for (const [page, credential] of [
      [operator, "operator.token"],
      [reviewer, "credentials/reviewer"],
      [peer, "credentials/peer"],
    ]) {
      await page.reload();
      await page
        .getByLabel("Role credential")
        .fill(readFileSync(join(dir, credential), "utf8"));
      await click(page, "Open workspace");
      await page
        .getByRole("heading", { name: "Contract review", exact: true })
        .waitFor();
    }
    assert.equal(await operator.locator("code").innerText(), task);
    await click(reviewer, "Refresh contract inbox");
    assert.equal(await reviewer.locator("samp").innerText(), task);
    console.log(
      JSON.stringify({
        event: "buyer-wait-restart",
        ...restart,
        execution: task,
        revision: after.revision,
        original_digest: digest,
        result: "retained",
      }),
    );
  }
  const seed = readFileSync(join(dir, "credentials/reviewer"), "utf8");
  const doc = async (revision, original = digest) => {
    const exchanged = await post("/local-access-token", seed, {});
    assert.equal(exchanged.status, 200);
    return post("/workforce/document", (await exchanged.json()).access_token, {
      task,
      revision,
      original,
    });
  };
  assert.equal((await doc(0)).status, 422);
  await click(reviewer, "Claim contract review");
  if (mode === "--covenant") {
    await click(reviewer, "Research title covenant");
    const parent = await reviewer.locator("code").innerText();
    assert.notEqual(parent, task);
    await click(reviewer, "Collect research");
    await reviewer
      .getByRole("heading", { name: "Research attached" })
      .waitFor();
    await reviewer
      .locator("summary")
      .filter({ hasText: "Title register version 1, section 3" })
      .click();
    await reviewer
      .getByText(/no structural alteration without written consent/)
      .waitFor();
    const db = new DatabaseSync(
      join(dir, "buyerlegal/.fastgentic/fixture/state/executions.sqlite"),
      { readOnly: true },
    );
    try {
      const saved = JSON.parse(
        db.prepare("SELECT record FROM executions WHERE id=?").get(parent)
          .record,
      );
      const child = JSON.parse(
        db.prepare("SELECT record FROM executions WHERE parent=?").get(parent)
          .record,
      );
      assert.equal(saved.actor, "reviewer");
      assert.equal(saved.status, "completed");
      assert.equal(JSON.parse(saved.input_json).topic, "covenant");
      const out = JSON.parse(child.output_json);
      assert.ok(out.tokens.output > 0);
      assert.equal(out.response.finding, "covenant_consent");
      assert.equal(
        out.source.passage,
        readFileSync(
          new URL("../knowledge/documents/title-register.md", import.meta.url),
          "utf8",
        ),
      );
      console.log(
        "Covenant research",
        task,
        parent,
        child.id,
        out.response.finding,
        out.source.digest,
        "generated tokens",
        out.tokens.output,
      );
    } finally {
      db.close();
    }
    await reviewer.screenshot({ path: join(shots, "covenant-research.png") });
    return;
  }
  if (mode === "--cancel") {
    const token = async (file) => {
      const response = await post(
        "/local-access-token",
        readFileSync(join(dir, file), "utf8"),
        {},
      );
      assert.equal(response.status, 200);
      return (await response.json()).access_token;
    };
    const action = {
      task,
      revision: 1,
      original: digest,
      action: { op: "cancel_review" },
    };
    // The claim refresh still owns the gateway permit until the inbox is rendered.
    await reviewer
      .getByRole("button", { name: "Cancel claimed review" })
      .waitFor();
    await reviewer.locator('section[aria-busy="false"]').first().waitFor();
    const relief = await token("credentials/relief");
    assert.equal((await post("/workforce/review", relief, action)).status, 422);
    await click(reviewer, "Cancel claimed review");
    await reviewer.getByText("Contract review cancelled · " + task).waitFor();
    await reviewer.locator('section[aria-busy="false"]').first().waitFor();
    assert.equal((await doc(2)).status, 422);
    assert.equal(
      (
        await post("/workforce/review", await token("credentials/relief"), {
          task,
          revision: 2,
        })
      ).status,
      422,
    );
    const revision = Number(
      (await operator.getByText(/^Waiting revision /).innerText())
        .split(" ")
        .at(-1),
    );
    const notifier = await login("credentials/notify");
    await notifier.getByLabel("Waiting execution").fill(task);
    await notifier.getByLabel("Waiting revision").fill(String(revision));
    await click(notifier, "Deliver notification");
    await notifier.getByText(task, { exact: true }).waitFor();
    await click(operator, "Collect review outcome");
    await operator.getByText("Contract review cancelled · " + task).waitFor();
    const work = join(dir, "buyerlegal/.fastgentic/fixture");
    const workforce = new DatabaseSync(join(work, "workforce/workforce.db"), {
      readOnly: true,
    });
    const state = new DatabaseSync(join(work, "state/executions.sqlite"), {
      readOnly: true,
    });
    try {
      const saved = workforce
        .prepare(
          "SELECT phase,assignee FROM review JOIN offer USING(tenant,task) WHERE task=?",
        )
        .get(task);
      assert.deepEqual({ ...saved }, { phase: "cancelled", assignee: null });
      const status = state
        .prepare(
          "SELECT json_extract(record,'$.status') status FROM executions WHERE id=?",
        )
        .get(task);
      assert.equal(status.status, "cancelled");
    } finally {
      workforce.close();
      state.close();
    }
    await operator.screenshot({
      path: join(shots, "cancelled-contract-review.png"),
    });
    await operator
      .getByLabel("Original contract DOCX")
      .setInputFiles(originalPath);
    await click(operator, "Open contract review");
    await operator.waitForFunction((previous) => {
      const receipt = document.querySelector("code")?.textContent;
      return receipt && receipt !== previous;
    }, task);
    const replacement = await operator.locator("code").innerText();
    assert.notEqual(replacement, task);
    await click(reviewer, "Refresh contract inbox");
    await reviewer.locator("samp").filter({ hasText: replacement }).waitFor();
    assert.equal(await reviewer.locator("samp").count(), 1);
    console.log(
      "Cancelled execution and workforce assignment",
      task,
      "reopened with fresh claim",
      replacement,
    );
    return;
  }
  await click(reviewer, "Retrieve original contract");
  const link = reviewer.getByRole("link", { name: "Download verified DOCX" });
  await link.waitFor();
  const transfer = reviewer.waitForEvent("download");
  await link.click();
  const downloaded = await transfer;
  assert.equal(downloaded.suggestedFilename(), "willow-contract-original.docx");
  const saved = join(dir, "downloaded-original.docx");
  await downloaded.saveAs(saved);
  assert.deepEqual(readFileSync(saved), original);
  assert.equal((await doc(0)).status, 422);
  assert.equal((await doc(1, "0".repeat(64))).status, 422);
  console.log("Verified original DOCX", original.length, "bytes", digest);
  const select = reviewer.getByLabel("Editor-verified contract");
  await select.setInputFiles({
    name: "copy.docx",
    mimeType: "application/octet-stream",
    buffer: original,
  });
  await click(reviewer, "Attach verified revision");
  await reviewer.getByRole("alert").waitFor();
  const file = fileURLToPath(
    new URL("../buyerlegal/documents/reviewed.docx", import.meta.url),
  );
  const report = JSON.parse(
    readFileSync(
      new URL("../buyerlegal/documents/editor.json", import.meta.url),
    ),
  );
  const xml = execFileSync("unzip", ["-p", file, "word/document.xml"], {
    encoding: "utf8",
    timeout: 5000,
    maxBuffer: 65536,
  });
  const edits = await reviewer.evaluate((xml) => {
    const doc = new DOMParser().parseFromString(xml, "application/xml");
    const w = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    return Object.fromEntries(
      ["ins", "del"].map((n) => [
        n,
        Array.from(doc.getElementsByTagNameNS(w, n), (e) => e.textContent).join(
          "",
        ),
      ]),
    );
  }, xml);
  assert.ok(edits.ins.includes(report.inserted));
  assert.ok(edits.del.includes(report.deleted));
  await select.setInputFiles(file);
  await click(reviewer, "Attach verified revision");
  await reviewer.getByText(report.reviewed, { exact: true }).waitFor();
  await reviewer.screenshot({
    path: join(shots, "verified-contract-version.png"),
  });
  if (mode === "--editor-only") {
    console.log(
      "Editor bridge rejected unchanged bytes and attached tracked DOCX",
      report.reviewed,
      "for task",
      task,
    );
    return;
  }
  await click(reviewer, "Research inspection period");
  const pending = await reviewer.locator("code").innerText();
  const token = readFileSync(join(dir, "operator.token"), "utf8");
  const forbidden = await post("/resume", token, { execution: pending });
  assert.ok(
    [403, 422].includes(forbidden.status),
    "Expected a rejected cross-owner resume, received " + forbidden.status,
  );
  await click(reviewer, "Cancel research");
  await reviewer.getByText("Research cancelled", { exact: true }).waitFor();
  const cancelled = await reviewer.locator("code").innerText();
  await click(reviewer, "Research inspection period");
  await click(reviewer, "Collect research");
  await reviewer.getByRole("heading", { name: "Research attached" }).waitFor();
  const parent = await reviewer.locator("code").innerText();
  assert.notEqual(cancelled, parent);
  assert.notEqual(task, parent);
  await reviewer.screenshot({ path: join(shots, "reviewer-research.png") });
  await click(peer, "Refresh peer inbox");
  await peer.locator('section[aria-busy="false"]').waitFor();
  assert.equal(
    await peer.getByText("Submitted contract", { exact: true }).count(),
    0,
  );
  const findings =
    "Tracked revision extends inspection to fifteen working days.";
  const enquiry = "Please provide the certificate for the fictional extension.";
  await reviewer.getByLabel("Enquiry for the seller firm").fill(enquiry);
  if (mode === "--case-review") {
    await reviewer
      .getByLabel("Covenant consent enquiry (optional)", { exact: true })
      .fill(
        "Please supply the consent applying to the fictional restrictive covenant.",
      );
  }
  await reviewer.getByLabel("Review findings").fill(findings);
  await click(reviewer, "Submit for peer review");
  await reviewer.getByText(/Submitted for independent review/).waitFor();
  const verify = async (actor, data) => {
    const credential = readFileSync(join(dir, "credentials", actor), "utf8");
    const response = await post("/local-access-token", credential, {});
    assert.equal(response.status, 200);
    return post(
      "/workforce/review",
      (await response.json()).access_token,
      data,
    );
  };
  const listed = await verify("peer", { op: "list_peer_reviews" });
  assert.equal(listed.status, 200);
  const rows = (await listed.json()).tasks;
  assert.equal(rows.length, 1);
  assert.equal(rows[0].task, task);
  const approve = {
    ...rows[0],
    action: { op: "peer_approve", reviewed: report.reviewed },
  };
  assert.equal((await verify("reviewer", approve)).status, 422);
  assert.equal(
    (
      await verify("peer", {
        ...approve,
        action: { op: "peer_approve", reviewed: digest },
      })
    ).status,
    422,
  );
  await click(peer, "Refresh peer inbox");
  await click(peer, "Inspect submitted contract");
  await peer.getByText(findings, { exact: true }).waitFor();
  await peer.getByText(enquiry, { exact: true }).waitFor();
  assert.equal(await peer.locator("del").innerText(), report.deleted);
  assert.equal(await peer.locator("ins").innerText(), report.inserted);
  await peer
    .getByRole("heading", { name: "Contract version history" })
    .waitFor();
  const pendingDownload = peer.waitForEvent("download");
  await peer.getByRole("link", { name: "Download submitted DOCX" }).click();
  const destination = join(dir, "downloaded-reviewed.docx");
  await (await pendingDownload).saveAs(destination);
  assert.deepEqual(readFileSync(destination), readFileSync(file));
  await peer.screenshot({
    path: join(shots, "independent-contract-review.png"),
  });
  await click(reviewer, "Withdraw submission");
  await reviewer
    .getByRole("button", { name: "Submit for peer review" })
    .waitFor();
  assert.equal((await verify("peer", approve)).status, 422);
  await click(reviewer, "Submit for peer review");
  await reviewer.getByText(/Submitted for independent review/).waitFor();
  await click(peer, "Refresh peer inbox");
  await click(peer, "Inspect submitted contract");
  await click(peer, "Return for revision");
  await peer.getByText(/Returned to author/).waitFor();
  await click(reviewer, "Refresh contract inbox");
  await reviewer
    .getByRole("button", { name: "Submit for peer review" })
    .waitFor();
  await reviewer
    .getByLabel("Review findings")
    .fill(findings + " Peer revision addressed.");
  await click(reviewer, "Submit for peer review");
  await reviewer.getByText(/Submitted for independent review/).waitFor();
  await click(peer, "Refresh peer inbox");
  await click(peer, "Inspect submitted contract");
  await peer
    .getByText(findings + " Peer revision addressed.", { exact: true })
    .waitFor();
  await click(peer, "Countersign contract");
  await peer.getByText(/Contract countersigned/).waitFor();
  assert.equal((await verify("peer", approve)).status, 422);
  const revision = Number(
    (await operator.getByText(/^Waiting revision /).innerText())
      .split(" ")
      .at(-1),
  );
  const event = {
    execution: task,
    revision,
    subscription: "review-FG-CONV-001",
    event_id: "peer-review-" + task + "-" + revision,
    payload: {},
  };
  const peerToken = await post(
    "/local-access-token",
    readFileSync(join(dir, "credentials/peer"), "utf8"),
    {},
  );
  assert.equal(
    (await post("/deliver", (await peerToken.json()).access_token, event))
      .status,
    422,
  );
  const notifier = await login("credentials/notify");
  await notifier.getByLabel("Waiting execution").fill(task);
  await notifier.getByLabel("Waiting revision").fill(String(revision));
  await click(notifier, "Deliver notification");
  await notifier.getByText(task, { exact: true }).waitFor();
  const notifyToken = await post(
    "/local-access-token",
    readFileSync(join(dir, "credentials/notify"), "utf8"),
    {},
  );
  const duplicate = await post(
    "/deliver",
    (await notifyToken.json()).access_token,
    event,
  );
  assert.equal(duplicate.status, 200);
  await operator.reload();
  await operator
    .getByLabel("Role credential")
    .fill(readFileSync(join(dir, "operator.token"), "utf8"));
  await click(operator, "Open workspace");
  assert.equal(await operator.locator("code").innerText(), task);
  await click(operator, "Collect review outcome");
  await operator.getByText(/Case review completed/).waitFor();
  await operator.screenshot({
    path: join(shots, "completed-contract-review.png"),
  });
  assert.deepEqual(errors, []);
  const work = join(dir, "buyerlegal/.fastgentic/fixture");
  const db = new DatabaseSync(join(work, "workforce/workforce.db"), {
    readOnly: true,
  });
  const store = new DatabaseSync(join(work, "state/executions.sqlite"), {
    readOnly: true,
  });
  try {
    const signed = db
      .prepare("SELECT phase,reviewer,peer,reviewed FROM review WHERE task=?")
      .get(task);
    assert.deepEqual(
      { ...signed },
      {
        phase: "completed",
        reviewer: "reviewer",
        peer: "peer",
        reviewed: report.reviewed,
      },
    );
    const returns = db
      .prepare(
        "SELECT actor,action,artifact FROM review_history WHERE task=? AND action IN ('withdraw_submission','request_revision') ORDER BY revision",
      )
      .all(task);
    assert.deepEqual(
      returns.map((r) => [r.actor, r.action, r.artifact]),
      [
        ["reviewer", "withdraw_submission", report.reviewed],
        ["peer", "request_revision", report.reviewed],
      ],
    );
    console.log("Submitted version reopened", JSON.stringify(returns));
    console.log("Independent countersignature", JSON.stringify(signed));
    const events = store
      .prepare("SELECT body FROM events WHERE event_id=?")
      .all(event.event_id);
    assert.equal(events.length, 1);
    assert.equal(JSON.parse(events[0].body).producer, "notify");
    const versions = db
      .prepare("SELECT original,reviewed FROM document_version WHERE task=?")
      .all(task);
    assert.deepEqual(
      versions.map((v) => [v.original, v.reviewed]),
      [[digest, report.reviewed]],
    );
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
    assert.equal(lookup(task).status, "completed");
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
}

if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  if (!process.argv[2])
    throw Error("Supply a freshly prepared legal workspace");
  const dir = resolve(process.argv[2]),
    procs = services();
  try {
    await startLegalModel(procs);
    await withGateway(dir, "buyerlegal", (url, browser) =>
      checkLegalReview(dir, url, browser, process.argv[3]),
    );
  } finally {
    await procs.close();
  }
}
