// Launch a fresh signed listener per wire request, retaining the same durable session.
import { SendMessageRequest, TaskState } from "@a2a-js/sdk";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { DatabaseSync } from "node:sqlite";
import {
  ClientFactory,
  DefaultAgentCardResolver,
  JsonRpcTransportFactory,
} from "@a2a-js/sdk/client";
import { openSession, read } from "../travel/runtime.mjs";
const work = mkdtempSync(join(tmpdir(), "fastgentic-task-control-"));
const address = "127.0.0.1:49315",
  origin = "http://" + address;
let site,
  view = "execute";
try {
  site = await openSession(work, "centre");
  const { token } = read(join(work, "session.json"));
  async function fetchImpl(input, init) {
    const url = new URL(input);
    assert.equal(url.origin, origin);
    assert.ok(["/rpc", "/.well-known/agent-card.json"].includes(url.pathname));
    const server = site.call("run", view, "api", "a2a", "adapter.a2a@1", {
      listen: address,
    });
    const signal = AbortSignal.timeout(90000);
    const exchange = async () => {
      const headers = new Headers(init?.headers);
      headers.set("Authorization", "Bearer " + token);
      while (!signal.aborted) {
        try {
          return await fetch(url, {
            ...init,
            headers,
            redirect: "error",
            signal,
          });
        } catch (error) {
          if (error.cause?.code !== "ECONNREFUSED") throw error;
          await delay(100, undefined, { signal });
        }
      }
      throw Error("Task listener did not start");
    };
    const [response] = await Promise.all([exchange(), server]);
    return response;
  }
  const factory = new ClientFactory({
    transports: [new JsonRpcTransportFactory({ fetchImpl })],
    cardResolver: new DefaultAgentCardResolver({ fetchImpl }),
  });
  const client = await factory.createFromUrl(origin);
  const submission = await client.sendMessage(
    SendMessageRequest.fromJSON({
      message: {
        role: "ROLE_USER",
        messageId: "CONTROL19",
        parts: [{ text: "early" }],
      },
      configuration: { returnImmediately: true },
    }),
  );
  const task = submission;
  assert.equal(task.status.state, TaskState.TASK_STATE_SUBMITTED);
  assert.ok(task.id && task.contextId);
  view = "read";
  assert.equal(
    (await client.getTask({ id: task.id })).status.state,
    TaskState.TASK_STATE_WORKING,
  );
  await assert.rejects(
    client.cancelTask({ id: task.id }),
    (error) => error.envelopeCode === -32001,
  );
  await site.close();
  site = await openSession(work, "centre");
  view = "control";
  await assert.rejects(
    client.cancelTask({ id: task.contextId }),
    (error) => error.envelopeCode === -32001,
  );
  await assert.rejects(
    client.cancelTask({ id: "unknown-task" }),
    (error) => error.envelopeCode === -32001,
  );
  const cancelled = await client.cancelTask({ id: task.id });
  assert.equal(cancelled.status.state, TaskState.TASK_STATE_CANCELED);
  assert.equal(cancelled.contextId, task.contextId);
  assert.equal(
    (await client.cancelTask({ id: task.id })).status.state,
    TaskState.TASK_STATE_CANCELED,
  );
  view = "read";
  assert.equal(
    (await client.getTask({ id: task.id })).status.state,
    TaskState.TASK_STATE_CANCELED,
  );
  const db = new DatabaseSync(join(site.dir, "state/executions.sqlite"), {
    readOnly: true,
  });
  try {
    const count = db
      .prepare(
        "SELECT count(*) n FROM outbox WHERE json_extract(payload,'$.execution')=? AND json_extract(payload,'$.kind')='cancelled'",
      )
      .get(task.id).n;
    assert.equal(count, 1);
    console.log(
      "A2A SDK recovered task",
      task.id,
      "after restart; scoped cancellation and replay produced",
      count,
      "durable cancellation event",
    );
  } finally {
    db.close();
  }
} finally {
  try {
    await site?.close();
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}
