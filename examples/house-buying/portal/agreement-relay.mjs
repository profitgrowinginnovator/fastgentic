import { deliveryOwner } from "../../parent-delivery.mjs";
import { once } from "node:events";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { DatabaseSync } from "node:sqlite";
import { createHash, randomBytes } from "node:crypto";
import { services } from "../../services.mjs";
import { claimableAgreement, processOffer } from "./process-offer.mjs";

// Keep the dispatcher gateway and all of its credentials private to the launcher.
export async function agreementGateway(dir) {
  const owner = deliveryOwner(dir);
  if (owner) return {
    async close() {},
    async run(_dir, op, actor, ...args) {
      if (op === "run") return owner(actor, args[0], args[2], undefined, true);
      if (op === "resume") return owner(actor, "$resume", { execution: args[0], revision: args[1] }, undefined, true);
      if (op === "deliver") {
        const [execution, revision, subscription, event_id, payload] = args;
        if (subscription !== actor + "_acceptance") throw Error("Unexpected subscription");
        return owner(actor, "$deliver", { execution, revision: Number(revision), event_id, payload }, undefined, true);
      }
      throw Error("Unsupported agreement operation");
    },
  };
  const work = mkdtempSync(join(tmpdir(), "willow-decisions-")),
    procs = services();
  try {
    mkdirSync(join(work, "web"), { mode: 0o700 });
    copyFileSync(join(dir, "deployment.json"), join(work, "workspace.json"));
    const routes = ["agree", "publish_offer_request"];
    writeFileSync(
      join(work, "profile.json"),
      JSON.stringify({
        actor: "engine",
        workspace_deployment: "workspace.json",
        event_delivery: ["buyer_acceptance", "seller_acceptance"],
        public: Object.fromEntries(
          routes.map((r) => [
            "coordinator." + r,
            [r, "coordinator." + r + "@1"],
          ]),
        ),
      }),
    );
    const credentials = Object.fromEntries(
      ["buyer", "seller", "offer_dispatch"].map((a) => [
        a,
        randomBytes(32).toString("hex"),
      ]),
    );
    writeFileSync(
      join(work, "digests.json"),
      JSON.stringify(
        Object.fromEntries(
          Object.entries(credentials).map(([a, k]) => [
            a,
            createHash("sha256")
              .update("Bearer " + k)
              .digest("hex"),
          ]),
        ),
      ),
    );
    const child = await procs.launch(
      "fastgentic",
      [
        "sdk",
        "serve",
        work,
        "--web-assets",
        join(work, "web"),
        "--principal-digests",
        join(work, "digests.json"),
        "--token-file",
        join(work, "operator.token"),
        "--port",
        "0",
      ],
      { stdio: ["ignore", "pipe", "inherit"] },
      "SIGINT",
    );
    const url = await Promise.race([
      once(child.stdout, "data", { signal: AbortSignal.timeout(30000) }).then(
        ([s]) => s.toString().trim(),
      ),
      once(child, "exit").then(() => {
        throw Error("Private agreement gateway stopped");
      }),
    ]);
    if (!/^http:\/\/127\.0\.0\.1:\d+$/.test(url))
      throw Error("Unexpected agreement gateway address");
    credentials.engine = readFileSync(join(work, "operator.token"), "utf8");
    const post = async (path, token, data) => {
      const r = await fetch(url + path, {
        method: "POST",
        headers: {
          Authorization: "Bearer " + token,
          "Content-Type": "application/json",
        },
        body: JSON.stringify(data),
        signal: AbortSignal.timeout(60000),
      });
      if (!r.ok)
        throw Error("Private agreement gateway returned HTTP " + r.status);
      return r.json();
    };
    const run = async (_dir, op, role, ...args) => {
      if (!Object.hasOwn(credentials, role))
        throw Error("Unknown agreement identity");
      const session = await post("/local-access-token", credentials[role], {});
      try {
        if (op === "resume")
          return await post("/resume", session.access_token, {
            execution: args[0],
          });
        if (op === "run" && routes.includes(args[0]))
          return await post(
            "/invoke/coordinator." + args[0],
            session.access_token,
            args[2],
          );
        if (op === "deliver") {
          const [execution, revision, subscription, event_id, payload] = args;
          return await post("/deliver", session.access_token, {
            execution,
            revision: Number(revision),
            subscription,
            event_id,
            payload,
          });
        }
        throw Error("Unsupported agreement operation");
      } finally {
        await post("/logout", session.access_token, {}).catch(() => {});
      }
    };
    return {
      run,
      close: async () => {
        try {
          await procs.close();
        } finally {
          rmSync(work, { force: true, recursive: true });
        }
      },
    };
  } catch (e) {
    await procs.close();
    rmSync(work, { force: true, recursive: true });
    throw e;
  }
}

export async function dispatchAgreement(dir) {
  const ledger = join(dir, "state/executions.sqlite");
  if (!existsSync(ledger)) return;
  const db = new DatabaseSync(join(dir, "sql/business.sqlite"), {
      readOnly: true,
    }),
    state = new DatabaseSync(ledger, { readOnly: true });
  let offer, record;
  try {
    offer = db
      .prepare(
        "SELECT case_id,revision,price_pence FROM offer WHERE case_id=? AND status='proposed'",
      )
      .get("FG-CONV-001");
    // Finish reconciliation if the signed guest has already promoted the proposal.
    const row = state
      .prepare(
        "SELECT record FROM executions WHERE json_extract(record,'$.route')='agree' AND json_extract(record,'$.tenant')='local' AND json_extract(record,'$.actor')='coordinator' ORDER BY rowid DESC LIMIT 1",
      )
      .get();
    if (row) {
      record = JSON.parse(row.record);
      const profile = JSON.parse(readFileSync(join(dir, "deployment.json")));
      const pinned = JSON.parse(
        JSON.parse(readFileSync(profile.routes.agree.release)).manifest,
      ).sha256;
      if (
        record.application_digest !== pinned ||
        record.contract !== "coordinator.agree@1" ||
        JSON.parse(record.input_json).case_id !== "FG-CONV-001"
      )
        throw Error("Unexpected coordinator agreement");
    }
    if (
      record &&
      offer &&
      JSON.parse(record.input_json).revision !== offer.revision
    )
      record = null;
    if (!offer && !record) return;
    if (record) {
      const pending = db
        .prepare(
          "SELECT 1 FROM offer_response WHERE execution=? AND outcome IS NULL LIMIT 1",
        )
        .get(record.id);
      if (
        record.status === "waiting" &&
        !["buyer_acceptance", "seller_acceptance"].includes(record.subscription)
      )
        return;
      if (!pending && !claimableAgreement(record)) {
        if (
          record.status !== "waiting" ||
          db
            .prepare(
              "SELECT 1 FROM offer_request WHERE execution=? AND revision=?",
            )
            .get(record.id, record.revision)
        )
          return;
      }
    }
  } finally {
    db.close();
    state.close();
  }
  const gateway = await agreementGateway(dir);
  try {
    if (!record) {
      const opened = await gateway.run(
        dir,
        "run",
        "engine",
        "agree",
        "coordinator.agree@1",
        offer,
      );
      record = { id: opened.execution, input_json: JSON.stringify(offer) };
    }
    // Durable execution input also restores the verification file after a launcher crash.
    const path = join(dir, "offer-" + record.id + ".json");
    if (!existsSync(path))
      writeFileSync(path, record.input_json, { mode: 0o600, flag: "wx" });
    return await processOffer(dir, record.id, gateway.run);
  } finally {
    await gateway.close();
  }
}
