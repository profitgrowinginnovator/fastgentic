import { estateCanCirculate } from "./estate-price-relay.mjs";
import { relayFundingAgreement } from "./funding-agreement.mjs";
import { relayAuthority } from "./authority-relay.mjs";
import { relaySellerStatement } from "./seller-statement.mjs";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as delay } from "node:timers/promises";
import { transferEnquiry } from "./enquiry-delivery.mjs";
import { dispatchAgreement } from "./agreement-relay.mjs";
import { relayInstruction } from "./instruction-relay.mjs";
import { relayProposal } from "./proposal-delivery.mjs";
import { invokeDelivery } from "./invoke-delivery.mjs";
const json = (path) => JSON.parse(readFileSync(path, "utf8"));
export async function relayEnquiry(buyer, seller) {
  if (json(join(seller, "deployment.json")).identities.a2a_peer) return;
  const destination = new DatabaseSync(join(seller, "sql/business.sqlite"), {
    readOnly: true,
  });
  let received;
  try {
    received = new Map(
      destination
        .prepare(
          "SELECT subject, review_task, question_text FROM question WHERE case_id=?",
        )
        .all("FG-CONV-001")
        .map((row) => [row.subject, row]),
    );
  } finally {
    destination.close();
  }
  const profile = json(join(buyer, "deployment.json"));
  const path = profile.routes.state.files.find(
    (f) => f.scope === "fs:state" && f.guest_path === "/data",
  )?.path;
  if (!path) throw Error("Missing private review store");
  const ledger = join(path, "executions.sqlite");
  if (!existsSync(ledger)) return; // Created on the first signed execution.
  const state = new DatabaseSync(ledger, {
    readOnly: true,
  });
  let candidate;
  try {
    candidate = state
      .prepare(
        "SELECT id FROM executions WHERE json_extract(record,'$.route')='review' AND json_extract(record,'$.status')='completed' AND json_extract(record,'$.actor')=? AND json_extract(record,'$.tenant')=? AND json_extract(record,'$.application_digest')=? ORDER BY rowid DESC LIMIT 1",
      )
      .get(
        profile.identities.engine.actor,
        profile.identities.engine.tenant,
        JSON.parse(json(profile.routes.review.release).manifest).sha256,
      );
  } finally {
    state.close();
  }
  if (candidate)
    return transferEnquiry(
      buyer,
      seller,
      candidate.id,
      (actor, route, body) =>
        invokeDelivery(seller, "sellerfirm", actor, route, body),
      received,
    );
}

export async function watchHandoffs(root, signal) {
  let failed = false,
    proposalFailed = false;
  let agreementFailed = false,
    statementFailed = false;
  const pendingAuthorities = new Set();
  const pendingInstructions = new Set();
  while (!signal.aborted) {
    try {
      const delivered = await relayEnquiry(
        join(root, "legal/buyerlegal"),
        join(root, "seller/sellerfirm"),
      );
      if (delivered)
        console.error(
          "Delivered independently countersigned enquiry to seller workspace.",
        );
      failed = false;
    } catch {
      if (!failed)
        console.error(
          "Enquiry delivery pending. Check case pairing, signed review, expiry and receiver availability.",
        );
      failed = true;
    }
    if (signal.aborted) return;
    try {
      const received = await relayProposal(
        join(root, "funding/buyerfunding"),
        join(root, "sale/coordinator"),
      );
      if (received)
        console.error(
          "Delivered buyer-firm price proposal to the coordinator.",
        );
      proposalFailed = false;
    } catch {
      if (!proposalFailed)
        console.error(
          "Price proposal delivery pending. Check pairing and the current sale revision.",
        );
      proposalFailed = true;
    }
    if (signal.aborted) return;
    try {
      if (await estateCanCirculate(root))
        await dispatchAgreement(join(root, "sale/coordinator"));
      if (signal.aborted) return;
      if (await relayFundingAgreement(root))
        console.error("Delivered the accepted revision to buyer funding.");
      agreementFailed = false;
    } catch {
      if (!agreementFailed)
        console.error(
          "Price agreement pending. Check the coordinator execution and queued signatures.",
        );
      agreementFailed = true;
    }
    if (signal.aborted) return;
    try {
      if (await relaySellerStatement(root))
        console.error("Delivered the reconciled seller statement.");
      statementFailed = false;
    } catch {
      if (!statementFailed)
        console.error(
          "Seller statement pending. Check the reconciled revision and the seller workspace.",
        );
      statementFailed = true;
    }
    for (const role of ["buyer", "seller"]) {
      if (signal.aborted) break;
      try {
        if (await relayAuthority(root, role))
          console.error("Recorded signed " + role + " exchange authority.");
        pendingAuthorities.delete(role);
      } catch {
        if (!pendingAuthorities.has(role))
          console.error(
            "Cannot confirm " +
              role +
              " exchange authority. Check the approved dossier, current revision and signature.",
          );
        pendingAuthorities.add(role);
      }
      if (signal.aborted) return;
      try {
        if (await relayInstruction(root, role))
          console.error("Recorded signed " + role + " instructions.");
        pendingInstructions.delete(role);
      } catch {
        if (!pendingInstructions.has(role))
          console.error(
            "Cannot record " +
              role +
              " instruction. Check its case, signature, expiry and availability.",
          );
        pendingInstructions.add(role);
      }
    }
    try {
      await delay(2500, undefined, { signal });
    } catch (e) {
      if (!signal.aborted) throw e;
    }
  }
}
