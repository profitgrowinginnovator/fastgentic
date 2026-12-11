// Local operator provides independent test identities and fictitious attestations.
import assert from "node:assert/strict";
import { createHash, generateKeyPairSync } from "node:crypto";
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { DatabaseSync } from "node:sqlite";
import {
  advance,
  deliver,
  makeDecision,
  open,
  prepare,
  host,
  provision,
} from "./session.mjs";
import { instruct, onboard } from "./instruction.mjs";
import { accept, consent, dossier } from "./legal-authority.mjs";
import { read, write } from "../../travel/runtime.mjs";
import { buyerFirm, verifyBuyer } from "../buyerfunding/firm.mjs";
import { receive, signProposal } from "./proposal.mjs";
process.umask(0o077);
const work = mkdtempSync(join(tmpdir(), "fg-settlement-")),
  dir = join(work, "coordinator");
const args = process.argv.slice(2);
const smooth = args.includes("--smooth");
if (smooth) args.splice(args.indexOf("--smooth"), 1);
const flag = args.findIndex((arg) =>
  ["--browser-evidence", "--completion-browser"].includes(arg),
);
const completionOnly = args[flag] === "--completion-browser";
let browserDir;
if (flag !== -1) {
  if (flag !== args.length - 2 || !args[flag + 1])
    throw Error("--browser-evidence requires a fresh output directory");
  browserDir = resolve(args.splice(flag, 2)[1]);
  mkdirSync(browserDir, { mode: 0o700 });
}
const exception = args[0] === "--exception";
const proofDir = exception ? null : args[0],
  complex = args[1] === "revised";
const base = { case_id: "FG-CONV-001", revision: complex ? 2 : 1 };
const price = complex ? 61500000 : 62500000;
const firmDigests = {};
const hash = (s) => createHash("sha256").update(s).digest("hex");
async function run(actor, route, body = {}) {
  let r = await host(dir, "run", actor, route, "coordinator." + route + "@1", {
    ...base,
    ...body,
  });
  for (let i = 0; i < 16 && r.status === "runnable"; i++)
    r = await host(dir, "resume", actor, r.execution);
  if (r.status !== "completed") throw Error("Execution failed: " + r.failure);
  console.log(route, r.execution);
  return JSON.parse(r.output_json);
}
const receipt = (actor, route) =>
  run(actor, route, { evidence: hash("fixture-report/" + route) });
const denied = async (promise) => assert.rejects(promise, /conflict|denied/i);
try {
  let browserHandover, browserCompletion, browserPaymentSafety;
  if (browserDir) {
    const { prepareCaseWorkspace } =
      await import("../portal/case-workspace.mjs");
    await prepareCaseWorkspace(work, true);
    const { execFileSync } = await import("node:child_process");
    const { fileURLToPath } = await import("node:url");
    execFileSync(
      process.execPath,
      [
        fileURLToPath(new URL("../portal/build.mjs", import.meta.url)),
        join(work, "web"),
      ],
      { timeout: 30000 },
    );
    ({ completionAction: browserCompletion } =
      await import("../portal/completion-browser-check.mjs"));
    ({ paymentSafetyAction: browserPaymentSafety } =
      await import("../portal/completion-browser-check.mjs"));
    ({ checkHandover: browserHandover } =
      await import("../portal/handover-check.mjs"));
  } else await prepare(dir);
  const blockers = () =>
    host(
      dir,
      "run",
      "coordinator",
      "case_blockers",
      "coordinator.case_blockers@1",
      { case_id: base.case_id },
    ).then((r) => JSON.parse(r.output_json));
  assert.equal((await blockers()).missing_instructions, 2);
  const parties = Object.fromEntries(
    ["buyer", "seller"].map((role) => [role, generateKeyPairSync("ed25519")]),
  );
  provision(
    dir,
    Object.fromEntries(
      Object.entries(parties).map(([role, key]) => [
        role,
        key.publicKey.export({ type: "spki", format: "pem" }),
      ]),
    ),
  );
  const intake = await host(
    dir,
    "run",
    "coordinator",
    "onboard_parties",
    "coordinator.onboard_parties@1",
    { case_id: base.case_id },
  );
  assert.equal(intake.status, "waiting", JSON.stringify(intake));
  const history = new DatabaseSync(join(dir, "state/executions.sqlite"), {
    readOnly: true,
  });
  let children;
  try {
    children = history
      .prepare(
        "SELECT id,json_extract(record,'$.route') AS route FROM executions WHERE parent=? ORDER BY route",
      )
      .all(intake.execution);
  } finally {
    history.close();
  }
  assert.equal(children.length, 2);
  const waiting = {};
  for (const { route, id } of children) {
    const role = route.replace(/_onboarding$/, "");
    const child = await host(dir, "resume", "coordinator", id);
    assert.equal(child.subscription, role + "_instructed");
    waiting[role] = child;
  }
  for (const role of ["buyer", "seller"]) {
    const instruction = instruct(
      role,
      base.case_id,
      parties[role].privateKey,
      role === "buyer" ? 30 : 32,
      role === "buyer" ? 32 : 35,
    );
    await denied(onboard(dir, { ...instruction, actor: "invented" }));
    assert.deepEqual(
      await onboard(dir, instruction),
      await onboard(dir, instruction),
    );
  }
  for (const role of ["buyer", "seller"]) {
    const w = waiting[role];
    await host(
      dir,
      "deliver",
      role,
      w.execution,
      String(w.revision),
      w.subscription,
      role + "-instructed",
      { choice: "instructed" },
    );
    assert.equal(
      (await host(dir, "resume", "coordinator", w.execution)).status,
      "completed",
    );
  }
  let joined = await host(dir, "resume", "coordinator", intake.execution);
  for (let i = 0; i < 8 && joined.status === "runnable"; i++)
    joined = await host(dir, "resume", "coordinator", intake.execution);
  assert.equal(joined.status, "completed", JSON.stringify(joined));
  console.log(
    "Joined independent buyer and seller onboarding",
    intake.execution,
    children,
  );
  const observer = await host(
    dir,
    "run",
    "coordinator",
    "follow_case",
    "coordinator.follow_case@1",
    { case_id: base.case_id },
  );
  assert.equal(observer.subscription, "completion_due");
  if (proofDir) {
    const call = await buyerFirm(
      join(work, "buyerfirm"),
      join(work, "buyer-authoring"),
    );
    const reviewers = read(join(proofDir, "review.json")),
      seller = read(join(proofDir, "seller.json")),
      advice = read(join(proofDir, "advice.json"));
    if (complex) {
      const proposal = await call("negotiator", "offer_propose_revision", {
        case_id: base.case_id,
        revision: 1,
        price_pence: price,
      });
      const transport = generateKeyPairSync("ed25519");
      write(join(dir, "proposal-authority.json"), {
        source: "buyer-firm",
        case_id: base.case_id,
        enabled: true,
        key: transport.publicKey.export({ type: "spki", format: "pem" }),
      });
      await receive(
        dir,
        signProposal(proposal.row, proposal.execution, transport.privateKey),
      );
      let state = await advance(dir, await open(dir));
      if (browserDir && !completionOnly) {
        const { browserDecision } =
          await import("../portal/offer-browser-check.mjs");
        const rejected = await browserDecision(
          work,
          "buyer",
          state,
          parties.buyer.privateKey,
          "decline",
          browserDir,
        );
        assert.equal(rejected.status, "failed");
        state = await advance(dir, await open(dir));
        for (const role of ["buyer", "seller"])
          state = await browserDecision(
            work,
            role,
            state,
            parties[role].privateKey,
            "accept",
            browserDir,
          );
      } else {
        for (const role of ["buyer", "seller"]) {
          assert.equal(state.subscription, role + "_acceptance");
          await deliver(
            dir,
            makeDecision(role, state, "accept", parties[role].privateKey),
          );
          state = await advance(
            dir,
            await host(dir, "resume", "engine", state.execution),
          );
        }
      }
      assert.equal(state.status, "completed");
    }
    const verified = await verifyBuyer(
      call,
      base,
      price,
      reviewers,
      seller,
      advice.aml,
    );
    firmDigests.buyer = hash(JSON.stringify([verified, reviewers]));
    firmDigests.seller = hash(
      JSON.stringify([seller, advice.draft_contract.digest]),
    );
    console.log(
      "Buyer clearance",
      verified.execution,
      verified.row,
      "case",
      observer.execution,
    );
  }
  await denied(receipt("estate_agent", "release_keys"));
  await denied(receipt("coordinator", "exchange"));
  if (browserDir && !completionOnly) {
    const { recordExchange } =
      await import("../portal/exchange-browser-check.mjs");
    await recordExchange(work, browserDir, false);
  }
  await denied(receipt("buyer_lawyer", "seller_legal"));
  await denied(receipt("buyer_lawyer", "buyer_legal"));
  const ledger = {
    lender: 50000000,
    buyer: price - 50000000 + 200000,
    deposit: 6250000,
    fees: 200000,
    redemption: 40000000,
    proceeds: price - 40000000,
  };
  await denied(
    run("settlement_clerk", "reconcile", { ...ledger, proceeds: 1 }),
  );
  await run("settlement_clerk", "reconcile", ledger);
  await denied(run("coordinator", "set_date", { due_day: 30 }));
  if (browserDir && !completionOnly) {
    await denied(run("coordinator", "set_date", { due_day: 32 }));
    const { checkDates } = await import("../portal/date-browser-check.mjs");
    await checkDates(work, browserDir, base.revision);
  }
  if (completionOnly) {
    for (const role of ["buyer", "seller"]) {
      await run(role, role + "_suggest_date", { previous: 0, day: 32 });
    }
  }
  await run("coordinator", "set_date", { due_day: 32 });
  const pairs = Object.fromEntries(
    ["buyer", "seller"].map((role) => [role, generateKeyPairSync("ed25519")]),
  );
  write(
    join(dir, "legal-keys.json"),
    Object.fromEntries(
      Object.entries(pairs).map(([role, pair]) => [
        role,
        {
          actor: role + "-lawyer",
          case_id: base.case_id,
          enabled: true,
          publicKey: pair.publicKey.export({ type: "spki", format: "pem" }),
        },
      ]),
    ),
  );
  for (const role of ["buyer", "seller"]) {
    const evidence = firmDigests[role] ?? hash("fixture-report/" + role);
    const digest = dossier(base.case_id, base.revision, 32, ledger, evidence);
    let signed;
    if (browserDir && !completionOnly) {
      const { approvalRequest } =
        await import("../portal/exchange-authority.mjs");
      const { signExchange } =
        await import("../portal/exchange-browser-check.mjs");
      const request = approvalRequest(dir, role, base.revision, evidence);
      assert.equal(request.dossier, digest);
      signed = await signExchange(
        work,
        browserDir,
        request,
        pairs[role].privateKey,
      );
    } else
      signed = consent(
        role,
        role + "-lawyer",
        base.case_id,
        base.revision,
        32,
        digest,
        pairs[role].privateKey,
      );
    await denied(accept(dir, { ...signed, due_day: 34 }, evidence));
    await denied(accept(dir, signed, hash("different firm dossier")));
    const saved = await accept(dir, signed, evidence);
    assert.deepEqual(await accept(dir, signed, evidence), saved);
  }
  if (browserDir && !completionOnly) {
    const { recordExchange } =
      await import("../portal/exchange-browser-check.mjs");
    await recordExchange(work, browserDir, true);
  } else await receipt("coordinator", "exchange");
  await denied(receipt("coordinator", "withdraw"));
  await denied(receipt("coordinator", "complete"));
  if (browserCompletion)
    await browserCompletion(
      work,
      "coordinator",
      "Completion reference",
      "Premature settlement",
      "Record completion",
      "Completion",
      browserDir,
      false,
    );
  await denied(run("clock", "date_reached", { clock_day: 31 }));
  if (browserCompletion)
    await browserCompletion(
      work,
      "clock",
      "Current case day",
      "32",
      "Advance demo case day",
      "Demo completion clock",
      browserDir,
    );
  else await run("clock", "date_reached", { clock_day: 32 });
  const elapsed = await host(
    dir,
    "deliver",
    "clock",
    observer.execution,
    String(observer.revision),
    "completion_due",
    "clock-32",
    { choice: "due" },
  );
  assert.equal(elapsed.status, "runnable");
  let suspended = await host(dir, "resume", "coordinator", observer.execution);
  for (let i = 0; i < 8 && suspended.status === "runnable"; i++)
    suspended = await host(dir, "resume", "coordinator", observer.execution);
  assert.equal(suspended.subscription, "registration_ack");
  await denied(receipt("coordinator", "complete"));
  if (browserCompletion)
    await browserCompletion(
      work,
      "funds_verifier",
      "Independent payment reference",
      "Synthetic independent payment confirmation",
      "Confirm receipt of funds",
      "Funds verification",
      browserDir,
    );
  else await receipt("funds_verifier", "confirm_funds");
  for (const msg of smooth
    ? []
    : ["changed account", "second changed account"]) {
    const alert = hash(msg),
      verification = hash("independent callback/" + msg);
    if (browserPaymentSafety)
      await browserPaymentSafety(work, "risk_officer", msg, null, browserDir);
    else await run("risk_officer", "report_fraud", { alert });
    await denied(receipt("coordinator", "complete"));
    await denied(run("risk_officer", "verify_payee", { alert, verification }));
    if (browserPaymentSafety)
      await browserPaymentSafety(
        work,
        "independent_verifier",
        msg,
        "independent callback/" + msg,
        browserDir,
      );
    else
      await run("independent_verifier", "verify_payee", {
        alert,
        verification,
      });
  }
  if (exception) {
    await receipt("coordinator", "escalate");
    await denied(receipt("coordinator", "complete"));
    assert.equal(
      (await run("coordinator", "case_status", { revision: undefined })).stage,
      "exchanged",
    );
    console.log(
      "Post-exchange withdrawal denied; legal escalation blocked completion",
      observer.execution,
    );
  } else {
    if (browserHandover)
      await browserHandover(work, browserDir, "pending", base.revision);
    if (browserCompletion)
      await browserCompletion(
        work,
        "coordinator",
        "Completion reference",
        "Willow confirmed settlement",
        "Record completion",
        "Completion",
        browserDir,
      );
    else await receipt("coordinator", "complete");
    if (browserHandover) {
      await browserHandover(work, browserDir, "completed", base.revision);
      await browserHandover(work, browserDir, "recovered", base.revision);
    } else {
      const keys = await receipt("estate_agent", "release_keys");
      assert.deepEqual(await receipt("estate_agent", "release_keys"), keys);
    }
    if (browserCompletion)
      await browserCompletion(
        work,
        "registrar",
        "Registration reference",
        "Willow demo registration",
        "Record title registration",
        "Title registration",
        browserDir,
      );
    else await receipt("registrar", "register");
    const ack = await host(
      dir,
      "deliver",
      "registrar",
      observer.execution,
      String(suspended.revision),
      "registration_ack",
      "registry-ack",
      { choice: "registered" },
    );
    let final = ack;
    for (let i = 0; i < 12 && final.status === "runnable"; i++)
      final = await host(dir, "resume", "coordinator", observer.execution);
    assert.equal(final.status, "completed", JSON.stringify(final));
    assert.deepEqual(JSON.parse(final.output_json), {
      case_id: base.case_id,
      revision: base.revision,
      stage: "registered",
    });
    assert.deepEqual(await blockers(), {
      ...base,
      pending_offer: 0,
      missing_instructions: 0,
      missing_legal: 0,
      missing_ledger: 0,
      missing_funds: 0,
      awaiting_date: 0,
      unresolved_alerts: 0,
      stopped: 0,
    });
    console.log("Registered case", observer.execution, final.output_json);
    const db = new DatabaseSync(join(dir, "sql/business.sqlite"), {
      readOnly: true,
    });
    try {
      assert.equal(
        db
          .prepare(
            "SELECT count(*) AS n FROM completion_event WHERE event='keys_released'",
          )
          .get().n,
        1,
      );
      assert.equal(
        db
          .prepare(
            "SELECT count(*) AS n FROM payment_hold WHERE verification IS NOT NULL",
          )
          .get().n,
        smooth ? 0 : 2,
      );
    } finally {
      db.close();
    }
    console.log(
      smooth
        ? "Smooth synthetic sale: valid evidence, no fraud escalation, one authorised key release and registration verified."
        : "Simulated completion, two independent fraud holds and one key release verified.",
    );
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
