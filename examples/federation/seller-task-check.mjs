import { interruptSellerListener } from "./interrupt-seller-listener.mjs";
// SDK client and bounded listener supervisor. Each request runs a new seller process.
import { SendMessageRequest, Task, TaskState } from "@a2a-js/sdk";
import {
  ClientFactory,
  DefaultAgentCardResolver,
  JsonRpcTransportFactory,
} from "@a2a-js/sdk/client";
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as delay } from "node:timers/promises";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { host } from "../conveyancing/deploy.mjs";
import { approvedReviewEnquiries } from "../conveyancing/portal/enquiry-delivery.mjs";
import { native, release, read, write } from "../travel/runtime.mjs";
import { sellerTaskAddress } from "./seller-task.mjs";
import { authorisedSellerResponse } from "./authorised-seller-response.mjs";
import { recoverSellerTask } from "./recover-seller-task.mjs";
const [source, review, path, mode] = process.argv.slice(2);
if (!path || !["cancel", "complete", "verify-completed"].includes(mode))
  throw Error(
    "Supply BUYER_WORKSPACE APPROVED_REVIEW SELLER_PORTAL cancel|complete|verify-completed [TASK_ID]",
  );
const workspace = resolve(path),
  seller = join(workspace, "sellerfirm");
const request = approvedReviewEnquiries(source, review);
const q = request.enquiries.find(
  (item) => item.subject === "extension-certificate",
);
assert.ok(q);
const input = {
  subject: q.subject,
  review_task: review,
  question_text: q.question,
  deadline: request.deadline,
};
const temp = mkdtempSync(join(tmpdir(), "fg-enquiry-task-"));
const payload = join(temp, "listen.json");
write(payload, { listen: sellerTaskAddress });
let route = "enquiry_task";
function query(file, sql, ...args) {
  const db = new DatabaseSync(join(seller, file), { readOnly: true });
  try {
    return db.prepare(sql).all(...args);
  } finally {
    db.close();
  }
}
try {
  const origin = "http://" + sellerTaskAddress;
  const fetchImpl = async (input, init) => {
    const url = new URL(input);
    const conn = read(join(workspace, route + ".json"));
    assert.equal(conn.origin, origin);
    assert.equal(url.origin, origin);
    assert.ok(["/.well-known/agent-card.json", "/rpc"].includes(url.pathname));
    const deployment = join(
      seller,
      route === "enquiry_task" ? "deployment.json" : route + ".deployment.json",
    );
    const server = native(join(release(), "fastgentic-host"), [
      "run",
      deployment,
      route,
      route,
      "adapter.a2a@1",
      payload,
    ]);
    const signal = AbortSignal.timeout(60000);
    const send = async () => {
      const headers = new Headers(init?.headers);
      headers.set("Authorization", "Bearer " + conn.token);
      while (!signal.aborted) {
        try {
          return await fetch(url, {
            ...init,
            headers,
            redirect: "error",
            signal,
          });
        } catch (e) {
          if (e.cause?.code !== "ECONNREFUSED") throw e;
          await delay(100, undefined, { signal });
        }
      }
      throw Error("No signed seller task listener available");
    };
    const [response] = await Promise.all([send(), server]);
    return response;
  };
  const factory = new ClientFactory({
    transports: [new JsonRpcTransportFactory({ fetchImpl })],
    cardResolver: new DefaultAgentCardResolver({ fetchImpl }),
  });
  const client = await factory.createFromUrl(origin);
  async function verifyResult(id) {
    route = "enquiry_status_peer";
    const done = await client.getTask({ id });
    assert.equal(done.status.state, TaskState.TASK_STATE_COMPLETED);
    const [record] = query(
      "state/executions.sqlite",
      "SELECT record FROM executions WHERE id=?",
      id,
    );
    assert.equal(done.contextId, JSON.parse(record.record).parent);
    const [approval] = query(
      "sql/business.sqlite",
      "SELECT o.* FROM seller_response_outbox o JOIN question q USING(case_id,subject,review_task,revision,evidence,reason) WHERE o.case_id=? AND o.review_task=? AND o.subject=? AND q.status='authorised'",
      request.case_id,
      review,
      q.subject,
    );
    assert.ok(approval);
    const [artifact] = Task.toJSON(done).artifacts;
    assert.equal(artifact.artifactId, "result");
    const result = JSON.parse(artifact.parts[0].text);
    assert.deepEqual(
      result,
      Object.fromEntries(
        [
          "case_id",
          "subject",
          "review_task",
          "revision",
          "evidence",
          "response_id",
          "reason",
        ].map((k) => [k, approval[k]]),
      ),
    );
    console.log(
      "Recovered completed seller task",
      id,
      "with approved execution",
      approval.response_id,
      "and evidence digest",
      result.evidence,
    );
  }
  if (mode === "verify-completed") {
    assert.ok(
      process.argv[6],
      "Supply the previously completed seller task ID",
    );
    await verifyResult(process.argv[6]);
  } else {
    const task = await client.sendMessage(
      SendMessageRequest.fromJSON({
        configuration: { returnImmediately: true },
        message: {
          messageId: review + "-track",
          role: "ROLE_USER",
          parts: [
            {
              data: {
                schema: "fastgentic.enquiry@1",
                recipient: "willow-seller-firm",
                resource: request.case_id,
                expires_ms: Date.now() + 300000,
                payload: input,
              },
            },
          ],
        },
      }),
    );
    assert.equal(task.status.state, TaskState.TASK_STATE_SUBMITTED);
    route = "enquiry_status_peer";
    assert.equal(
      (await client.getTask({ id: task.id })).status.state,
      TaskState.TASK_STATE_WORKING,
    );
    await assert.rejects(
      client.cancelTask({ id: task.id }),
      (e) => e.envelopeCode === -32001,
    );
    const advance = async (state) => {
      for (let n = 0; n < 12 && state.status === "runnable"; n++)
        state = await host(seller, "resume", "enquiry_task", task.id);
      return state;
    };
    const wait = await advance(
      await host(seller, "resume", "enquiry_task", task.id),
    );
    assert.equal(
      wait.subscription,
      "authorised_response",
      JSON.stringify(wait),
    );
    assert.equal(
      (await client.getTask({ id: task.id })).status.state,
      TaskState.TASK_STATE_INPUT_REQUIRED,
    );
    assert.equal(
      (await recoverSellerTask(seller, task.id)).subscription,
      "authorised_response",
    );
    await interruptSellerListener(seller, payload);
    assert.equal(
      (await client.getTask({ id: task.id })).status.state,
      TaskState.TASK_STATE_INPUT_REQUIRED,
    );
    console.log(
      "Replacement seller process recovered the original pending child after SIGKILL.",
    );
    const wake = () =>
      host(
        seller,
        "deliver",
        "seller_notifier",
        task.id,
        String(wait.revision),
        "authorised_response",
        "notify-" + task.id,
        { choice: "ready" },
      );
    if (mode === "cancel") {
      route = "enquiry_cancel_peer";
      await assert.rejects(
        client.cancelTask({ id: task.contextId }),
        (e) => e.envelopeCode === -32001,
      );
      for (let i = 0; i < 2; i++)
        assert.equal(
          (await client.cancelTask({ id: task.id })).status.state,
          TaskState.TASK_STATE_CANCELED,
        );
      route = "enquiry_status_peer";
      assert.equal(
        (await client.getTask({ id: task.id })).status.state,
        TaskState.TASK_STATE_CANCELED,
      );
      await assert.rejects(wake(), /conflict|denied/i);
      assert.equal(
        (await recoverSellerTask(seller, task.id)).status,
        "cancelled",
      );
      const effects = query(
        "state/executions.sqlite",
        "SELECT count(*) n FROM outbox WHERE json_extract(payload,'$.execution')=? AND json_extract(payload,'$.kind')='cancelled'",
        task.id,
      );
      assert.equal(effects[0].n, 1);
      const [row] = query(
        "sql/business.sqlite",
        "SELECT status,revision FROM question WHERE case_id=? AND subject=? AND review_task=?",
        request.case_id,
        q.subject,
        review,
      );
      assert.equal(row.status, "open");
      assert.equal(row.revision, 1);
      console.log(
        "Remote child",
        task.id,
        "reported input required after restart. Read-only cancellation was denied; authorised cancellation and its replay recorded one cancellation and preserved the committed enquiry at revision 1.",
      );
    } else {
      const browser = fileURLToPath(
        new URL(
          "../conveyancing/portal/seller-browser-check.mjs",
          import.meta.url,
        ),
      );
      await promisify(execFile)(
        process.execPath,
        [browser, workspace, "--authorise-only"],
        { timeout: 300000 },
      );
      const [approval] = query(
        "state/executions.sqlite",
        "SELECT id FROM executions WHERE json_extract(record,'$.route')='authorise' AND json_extract(record,'$.status')='completed'",
      );
      const { payload } = await authorisedSellerResponse(seller, approval.id);
      assert.equal(payload.review_task, review);
      assert.equal(
        (await advance(await recoverSellerTask(seller, task.id))).status,
        "completed",
      );
      await verifyResult(task.id);
    }
  }
} finally {
  rmSync(temp, { recursive: true, force: true });
}
