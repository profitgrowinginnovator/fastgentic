// Replace an owned real gateway while its durable buyer review is waiting.
import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { readFileSync, existsSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { startWorkbench } from "../house-buying/portal/visitor.mjs";
import { services } from "../services.mjs";
const root = resolve(process.argv[2]),
  work = join(root, "legal"),
  state = join(work, "buyerlegal/.fastgentic/fixture/state/executions.sqlite");
const snapshot = () => {
  const db = new DatabaseSync(state, { readOnly: true });
  try {
    return db
      .prepare(
        "SELECT id,record FROM executions WHERE json_extract(record,'$.route')='review' AND json_extract(record,'$.status')='waiting' ORDER BY id",
      )
      .all();
  } finally {
    db.close();
  }
};
const before = snapshot();
assert.equal(before.length, 1);
const procs = services();
let handles;
try {
  handles = await startWorkbench(
    [{ label: "Contract review", work, app: "buyerlegal" }],
    join(root, "web"),
    procs,
  );
  const gateway = handles.gateways[0],
    url = gateway.url,
    oldToken = readFileSync(join(work, "operator.token"), "utf8");
  const receipt = await gateway.restart();
  assert.notEqual(receipt.pid_before, receipt.pid_after);
  assert.equal(gateway.url, url);
  assert.deepEqual(snapshot(), before);
  const request = (token) =>
    fetch(url + "/whoami", {
      method: "POST",
      headers: {
        "content-type": "application/json",
        Authorization: "Bearer " + token,
      },
      body: "{}",
      signal: AbortSignal.timeout(10000),
    });
  assert.equal((await request(oldToken)).status, 401);
  assert.equal(
    (await request(readFileSync(join(work, "operator.token"), "utf8"))).status,
    200,
  );
  console.log(
    JSON.stringify({
      event: "owned-buyer-gateway-restart",
      ...receipt,
      execution: before[0].id,
      state: "waiting",
      record_unchanged: true,
      old_session_denied: true,
      scope: "disposable gateway; no persisted WASM stack",
      result: "passed",
    }),
  );
} finally {
  await handles?.close();
  await procs.close();
}
assert.equal(existsSync(join(work, "operator.token")), false);
