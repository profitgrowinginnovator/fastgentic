// Local manual-mode delivery service. It carries approved facts; it never makes a human decision.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { open } from "node:fs/promises";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { once } from "node:events";
import { createHash, verify } from "node:crypto";
import { acknowledgement } from "../house-buying/coordinator/readiness-message.mjs";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as delay } from "node:timers/promises";
import { deliveryOwner } from "../parent-delivery.mjs";
import { services } from "../services.mjs";

const read = (file) => JSON.parse(readFileSync(file, "utf8"));
function rows(file, sql, ...args) {
  if (!existsSync(file)) return [];
  const db = new DatabaseSync(file, { readOnly: true });
  try {
    return db.prepare(sql).all(...args);
  } finally {
    db.close();
  }
}
function latest(root, folder, route, profileName = "deployment.json") {
  const firm = join(root, folder),
    profile = read(join(firm, profileName));
  const mount = profile.routes.state.files.find(
    (f) => f.scope === "fs:state" && f.guest_path === "/data",
  );
  if (!mount) throw Error("Missing signed execution mount");
  const row = rows(
    join(resolve(firm, mount.path), "executions.sqlite"),
    "SELECT id,record FROM executions WHERE json_extract(record,'$.route')=? AND json_extract(record,'$.status')='completed' ORDER BY rowid DESC LIMIT 1",
    route,
  )[0];
  return (
    row && {
      id: row.id,
      output: JSON.parse(JSON.parse(row.record).output_json),
    }
  );
}
export function currentAcknowledgement(root, role, proof) {
  const path = join(root, "instructions", role + "-peer-ack.json");
  if (!existsSync(path)) return false;
  const ack = read(path);
  if (!/^[a-f0-9]{128}$/.test(ack.signature ?? "")) return false;
  const peer = role === "buyer" ? "seller" : "funding";
  return verify(
    null,
    Buffer.from(acknowledgement(proof.document)),
    readFileSync(join(root, peer, "readiness-receipt.pub")),
    Buffer.from(ack.signature, "hex"),
  );
}
export function pendingDeliveries(root) {
  root = resolve(root);
  const todo = [],
    estate = join(root, "portfolio/estatefirm/sql/business.sqlite");
  const business = (folder, sql, ...args) =>
    rows(join(root, folder, "sql/business.sqlite"), sql, ...args);
  const add = (kind, role, execution, extra) => {
    if (execution)
      todo.push({ kind, role, id: execution.id, ...(extra ? { extra } : {}) });
  };
  const review = latest(root, "legal/buyerlegal", "review");
  if (
    review &&
    business(
      "seller/sellerfirm",
      "SELECT subject FROM question WHERE review_task=?",
      review.id,
    ).length < 2
  )
    add("enquiry", "seller", review);
  const proposal = latest(
    root,
    "funding/buyerfunding",
    "offer_propose_revision",
  );
  if (
    proposal &&
    !rows(
      estate,
      "SELECT 1 FROM proposal_receipt WHERE proposal_id=?",
      proposal.id,
    ).length
  )
    add("proposal", "buyer", proposal);
  const circulation = latest(
    root,
    "portfolio/estatefirm",
    "circulate_survey_offer",
  );
  for (const role of ["buyer", "seller"]) {
    const folder =
      role === "buyer" ? "funding/buyerfunding" : "seller/sellerfirm";
    if (
      circulation &&
      !business(
        folder,
        "SELECT 1 FROM client_terms WHERE revision=? AND price_pence=?",
        circulation.output.revision,
        circulation.output.price_pence,
      ).length
    )
      add("circulate", role, circulation);
    const decision = latest(root, folder, "instruct_estate");
    if (
      decision &&
      !rows(
        estate,
        "SELECT 1 FROM peer_price_decision WHERE revision=? AND role=? AND proposal_id=? AND decision=?",
        decision.output.revision,
        role,
        decision.output.proposal_id,
        decision.output.decision,
      ).length
    )
      add("decide", role, decision);
    const day = latest(root, folder, "share_completion_day");
    if (
      day &&
      !rows(
        estate,
        "SELECT 1 FROM peer_date WHERE revision=? AND role=? AND sequence=? AND day=? AND proposal_id=?",
        day.output.revision,
        role,
        day.output.sequence,
        day.output.day,
        day.output.proposal_id,
      ).length
    )
      add("day", role, day);
    const path = join(root, "instructions", role + "-exchange-authority.json");
    if (existsSync(path)) {
      const proof = read(path);
      if (proof.peer_readiness && proof.expiry > Date.now()) {
        const id = createHash("sha256")
          .update(JSON.stringify(proof.peer_readiness))
          .digest("hex");
        if (!currentAcknowledgement(root, role, proof.peer_readiness))
          add("readiness", role, { id });
      }
    }
  }
  const intake = latest(root, "sale/coordinator", "record_buyer_offer");
  for (const [phase, route] of [
    ["exchanged", "exchange"],
    ["completed", "complete"],
  ]) {
    const event = latest(root, "sale/coordinator", route);
    if (
      intake &&
      event &&
      !rows(
        estate,
        "SELECT 1 FROM peer_milestone WHERE revision=? AND phase=?",
        event.output.revision,
        phase,
      ).length
    )
      add("milestone", phase, event, intake.id);
  }
  const aml = latest(root, "advice/buyer-firm", "aml", "durable.json");
  const offer = business(
    "funding/buyerfunding",
    "SELECT revision FROM offer WHERE status='accepted' ORDER BY revision DESC LIMIT 1",
  )[0];
  const legalReady =
    business(
      "seller/sellerfirm",
      "SELECT 1 FROM question WHERE status='closed'",
    ).length === 2;
  const gift = business(
    "funding/buyerfunding",
    "SELECT task FROM gift_submission ORDER BY revision DESC LIMIT 1",
  )[0];
  const giftReady =
    gift &&
    rows(
      join(root, "funding/buyerfunding/workforce/workforce.db"),
      "SELECT 1 FROM offer o JOIN review_history h USING(tenant,task) WHERE o.task=? AND o.skill='gift-review' AND h.actor=o.assignee AND h.action='claim' LIMIT 1",
      gift.task,
    ).length > 0;
  if (
    aml?.output.status === "draft" &&
    offer &&
    legalReady &&
    giftReady &&
    business(
      "funding/buyerfunding",
      "SELECT 1 FROM review_support WHERE revision=?",
      offer.revision,
    ).length < 3
  )
    add("support", String(offer.revision), aml);
  return todo;
}

export async function watchTransport(root, signal, options = {}) {
  const owned = services(),
    attempts = new Map(),
    done = new Set();
  const journal = await open(join(root, "transport-audit.jsonl"), "a", 0o600);
  pendingDeliveries(root); // Fail startup on an incompatible store before advertising readiness.
  if (!options.kinds && process.send) process.send({ ready: "approved-message-carrier" });
  let count = 0;
  const deadline = Date.now() + (options.budgetMs ?? 4 * 60 * 60_000);
  const audit = async (event) => {
    await journal.write(
      JSON.stringify({
        version: 1,
        at: new Date().toISOString(),
        source: "approved-message-carrier",
        ...event,
      }) + "\n",
    );
    await journal.sync();
  };
  const abort = () => {
    void owned.close();
  };
  signal.addEventListener("abort", abort, { once: true });
  try {
    while (!signal.aborted && Date.now() < deadline && count < 128) {
      let pending;
      try {
        pending = pendingDeliveries(root);
      } catch (error) {
        if (![5, 6, 776].includes(error.errcode)) throw error;
        pending = [];
      }
      for (const item of pending) {
        if (signal.aborted) break;
        if (options.kinds && !options.kinds.includes(item.kind)) continue;
        const key = JSON.stringify(item),
          attempted = attempts.get(key) ?? 0;
        if (done.has(key) || attempted >= 3) continue;
        attempts.set(key, attempted + 1);
        count++;
        await audit({ ...item, phase: "intent", attempt: attempted + 1 });
        if ((item.kind === "enquiry" && deliveryOwner(join(root, "seller/sellerfirm"))) ||
            (item.kind === "proposal" && deliveryOwner(join(root, "portfolio/estatefirm")))) {
          // The signed listener lives in the workspace process. Keep the
          // protocol client here so only the supervisor owns the private pipe.
          try {
            const { carry } = await import("./transport-worker.mjs");
            await carry(root, item.kind, item.role, item.id);
            done.add(key);
            await audit({ ...item, phase: "receipt", attempt: attempted + 1 });
          } catch {
            await audit({ ...item, phase: "unconfirmed", attempt: attempted + 1 });
            attempts.set(key, 3);
          }
          continue;
        }
        const support = item.kind === "support";
        const script = support
          ? "../house-buying/portal/collect-review-support.mjs"
          : "./transport-worker.mjs";
        const args = support
          ? [root, item.role, item.id]
          : [
              root,
              item.kind,
              item.role,
              item.id,
              ...(item.extra ? [item.extra] : []),
            ];
        const child = await owned.launch(
          process.execPath,
          options.compiledWorker ? [support ? "--support" : "--carry", ...args] : [fileURLToPath(new URL(script, import.meta.url)), ...args],
          {
            stdio: ["ignore", "ignore", "pipe"],
            env: {
              ...process.env,
              FASTGENTIC_PROTOCOL_AUDIT: join(root, "protocol-events.jsonl"),
            },
          },
        );
        let diagnostic = "";
        child.stderr.on("data", (chunk) => {
          diagnostic = (diagnostic + chunk.toString()).slice(-8192);
        });
        const exited = once(child, "exit");
        let forceTimer;
        const timer = setTimeout(() => {
          owned.signalOwned(child, "SIGTERM");
          forceTimer = setTimeout(() => {
            if (child.exitCode === null && child.signalCode === null)
              owned.signalOwned(child, "SIGKILL");
          }, 4000);
        }, 120000);
        let status;
        try {
          status = await exited;
        } finally {
          clearTimeout(timer);
          clearTimeout(forceTimer);
        }
        if (status[0] === 0) done.add(key);
        else
          writeFileSync(join(root, "transport-last-error.log"), diagnostic, {
            mode: 0o600,
          });
        await audit({
          ...item,
          phase: status[0] === 0 ? "receipt" : "unconfirmed",
          attempt: attempted + 1,
        });
        console.error(
          "Manual transport",
          item.kind,
          item.role,
          status[0] === 0
            ? "verified"
            : "pending; inspect private transport audit and source evidence",
        );
      }
      if (options.once) break;
      await delay(2500, undefined, { signal }).catch((error) => {
        if (!signal.aborted) throw error;
      });
    }
    if (!signal.aborted && !options.once)
      console.error(
        "Manual transport budget ended; resume this isolated session to continue.",
      );
  } finally {
    signal.removeEventListener("abort", abort);
    await owned.close();
    await journal.close();
  }
}
standaloneCommand: if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [root] = process.argv.slice(2);
  if (!root) throw Error("Supply one private showcase directory");
  const controller = new AbortController();
  const stop = () => controller.abort();
  for (const name of ["SIGINT", "SIGTERM"]) process.on(name, stop);
  try {
    await watchTransport(resolve(root), controller.signal);
  } finally {
    for (const name of ["SIGINT", "SIGTERM"]) process.off(name, stop);
  }
}
