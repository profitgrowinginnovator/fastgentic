import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as delay } from "node:timers/promises";
import { transferEnquiry } from "./enquiry-delivery.mjs";
import { relayInstruction } from "./instruction-relay.mjs";
import { relayProposal } from "./proposal-delivery.mjs";
import { invokeDelivery } from "./invoke-delivery.mjs";
const json = (path) => JSON.parse(readFileSync(path, "utf8"));
export async function relayEnquiry(buyer, seller) {
  const destination = new DatabaseSync(join(seller, "sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    if (
      destination
        .prepare("SELECT 1 FROM question WHERE case_id=? AND subject=?")
        .get("FG-CONV-001", "extension-certificate")
    )
      return;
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
  let candidates;
  try {
    candidates = state
      .prepare(
        "SELECT id FROM executions WHERE json_extract(record,'$.route')='review' AND json_extract(record,'$.status')='completed' AND json_extract(record,'$.actor')=? AND json_extract(record,'$.tenant')=? AND json_extract(record,'$.application_digest')=? ORDER BY rowid DESC LIMIT 16",
      )
      .all(
        profile.identities.engine.actor,
        profile.identities.engine.tenant,
        JSON.parse(json(profile.routes.review.release).manifest).sha256,
      );
  } finally {
    state.close();
  }
  for (const { id } of candidates) {
    try {
      return await transferEnquiry(buyer, seller, id, (actor, route, body) =>
        invokeDelivery(seller, "sellerfirm", actor, route, body),
      );
    } catch (error) {
      if (id === candidates.at(-1).id) throw error;
    }
  }
}

export async function watchEnquiries(root, signal) {
  let failed = false,
    proposalFailed = false;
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
    for (const role of ["buyer", "seller"]) {
      if (signal.aborted) break;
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
