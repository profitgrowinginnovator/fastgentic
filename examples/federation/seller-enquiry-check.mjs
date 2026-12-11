// Exercise the real seller firm's signed case records through A2A 1.0 JSON-RPC.
import { Message, SendMessageRequest } from "@a2a-js/sdk";
import {
  ClientFactory,
  DefaultAgentCardResolver,
  JsonRpcTransportFactory,
} from "@a2a-js/sdk/client";
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { sellerInbox, provisionConnection } from "./seller-inbox.mjs";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { deployFirm, host } from "../conveyancing/deploy.mjs";
import { read } from "../travel/runtime.mjs";
const work = mkdtempSync(join(tmpdir(), "fastgentic-seller-a2a-"));
const dir = join(work, "seller"),
  tenant = "willow-seller-firm",
  caseId = "FG-CONV-001",
  address = "127.0.0.1:49539",
  origin = "http://" + address;
const source = fileURLToPath(
  new URL("../conveyancing/sellerfirm/", import.meta.url),
);
const inbox = sellerInbox(
  tenant,
  read(join(source, "records.json")).capabilities.raise_enquiry.permissions,
  address,
);
const { token } = inbox.connection;
try {
  await deployFirm(
    dir,
    source,
    tenant,
    {
      peer: inbox.identity,
      store: {
        actor: "store",
        tenant,
        scopes: ["invoke:state", "execution-store.manage", "fs:state"],
      },
    },
    () => inbox.infrastructure,
  );
  async function fetchImpl(url, init) {
    assert.equal(new URL(url).origin, origin);
    const signal = AbortSignal.timeout(45000);
    async function exchange() {
      const headers = new Headers(init?.headers);
      headers.set("Authorization", "Bearer " + token);
      while (true) {
        try {
          return await fetch(url, {
            ...init,
            headers,
            signal,
            redirect: "error",
          });
        } catch (error) {
          if (error.cause?.code !== "ECONNREFUSED") throw error;
          await delay(100, undefined, { signal });
        }
      }
    }
    const [, response] = await Promise.all([
      host(dir, "run", "peer", "a2a", "adapter.a2a@1", { listen: address }),
      exchange(),
    ]);
    return response;
  }
  const factory = new ClientFactory({
    transports: [new JsonRpcTransportFactory({ fetchImpl })],
    cardResolver: new DefaultAgentCardResolver({ fetchImpl }),
  });
  const client = await factory.createFromUrl(origin);
  const data = {
    schema: "fastgentic.enquiry@1",
    recipient: tenant,
    resource: caseId,
    expires_ms: Date.now() + 1800000,
    payload: {
      subject: "synthetic-certificate",
      question_text: "Please supply the extension certificate.",
      review_task: "buyer-review-19",
      deadline: Date.now() + 3600000,
    },
  };
  const send = (body) =>
    client.sendMessage(
      SendMessageRequest.fromJSON({
        message: {
          role: "ROLE_USER",
          messageId: "enquiry-19",
          parts: [{ data: body }],
        },
      }),
    );
  const invalid = (err) => err.envelopeCode === -32602;
  for (const overrides of [
    { recipient: "estate-agent" },
    { resource: "unassigned" },
    { expires_ms: 0 },
    { schema: "unknown" },
    { sender: "seller-conveyancer" },
    { payload: { ...data.payload, case_id: "other" } },
  ]) {
    await assert.rejects(send({ ...data, ...overrides }), invalid);
  }
  const first = await send(data);
  const receipt = Message.toJSON(first).parts[0].data;
  assert.equal(receipt.case_id, caseId);
  assert.equal(receipt.revision, 1);
  assert.equal(receipt.review_task, data.payload.review_task);
  const again = await send(data);
  assert.deepEqual(first.parts, again.parts);
  const db = new DatabaseSync(join(dir, "sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    const row = db
      .prepare(
        "SELECT case_id,question_text,status,revision FROM question WHERE subject=?",
      )
      .get(data.payload.subject);
    assert.equal(row.case_id, caseId);
    assert.equal(row.status, "open");
    assert.equal(row.revision, 1);
    assert.equal(row.question_text, data.payload.question_text);
    assert.equal(db.prepare("SELECT count(*) n FROM question").get().n, 1);
    console.log(
      "Official A2A SDK delivered one open enquiry at revision 1 across restarted seller listeners; six invalid envelopes rejected.",
    );
  } finally {
    db.close();
  }
  // Optional: replay a real, already countersigned review from a buyer-owned deployment.
  if (process.argv.length > 2) {
    const [buyer, task, total] = process.argv.slice(2);
    const count = Number(total);
    if (!task || ![1, 2].includes(count))
      throw Error(
        "Supply BUYER_WORKSPACE REVIEW_EXECUTION APPROVED_QUESTION_COUNT",
      );
    const profile = join(work, "buyer-peer.json");
    provisionConnection(profile, inbox.connection);
    const script = fileURLToPath(new URL("buyer-enquiry.mjs", import.meta.url));
    const sendBuyer = (id) =>
      promisify(execFile)(process.execPath, [script, buyer, id, profile], {
        timeout: 130000,
      });
    await assert.rejects(
      sendBuyer("local-0-0"),
      /Expected a completed buyer-firm contract review/,
    );
    for (let attempt = 0; attempt < 2; attempt++) {
      const serve = async () => {
        for (let i = 0; i < count + 1; i++)
          await host(dir, "run", "peer", "a2a", "adapter.a2a@1", {
            listen: address,
          });
      };
      const [{ stdout }] = await Promise.all([sendBuyer(task), serve()]);
      const receipts = stdout
        .trim()
        .split("\n")
        .map((line) => JSON.parse(line));
      assert.equal(receipts.length, count);
      for (const r of receipts) assert.equal(r.review_task, task);
    }
    const ledger = new DatabaseSync(join(dir, "sql/business.sqlite"), {
      readOnly: true,
    });
    try {
      const received = ledger
        .prepare(
          "SELECT subject,revision,status FROM question WHERE review_task=? ORDER BY subject",
        )
        .all(task);
      assert.equal(received.length, count);
      assert.ok(
        received.every((row) => row.revision === 1 && row.status === "open"),
      );
      console.log(
        "Countersigned buyer review",
        task,
        "replayed across independent seller listeners;",
        count,
        "distinct open enquiries at revision 1.",
      );
    } finally {
      ledger.close();
    }
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
