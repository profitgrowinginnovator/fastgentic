// Independent client for the installed synthetic Network and Travel fixtures.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";

function read(path, inspect) {
  const db = new DatabaseSync(path, { readOnly: true });
  try {
    return inspect(db);
  } finally {
    db.close();
  }
}

// Include the complete record, event, receipt and peer ledgers without logging rows.
function snapshot(root) {
  const hash = createHash("sha256");
  for (const path of [
    "project/records/business.sqlite",
    "peer/state/executions.sqlite",
    "project/historystate/executions.sqlite",
  ]) {
    read(join(root, path), (db) => {
      db.exec("BEGIN");
      const tables = db
        .prepare(
          "SELECT name FROM sqlite_schema WHERE type='table' ORDER BY name",
        )
        .all();
      assert.ok(tables.length);
      for (const { name } of tables) {
        assert.match(name, /^[a-zA-Z0-9_]+$/);
        const rows = db.prepare('SELECT * FROM "' + name + '"').all();
        hash.update(
          JSON.stringify([
            path,
            name,
            rows.map((r) => JSON.stringify(r)).sort(),
          ]),
        );
      }
    });
  }
  return hash.digest("hex");
}

export async function verifyAssignmentReplay(
  session,
  url,
  route,
  actors,
  code,
) {
  const base = new URL(url);
  assert.equal(base.hostname, "127.0.0.1");
  const root = join(session, "workspace");
  const inputs = read(
    join(root, "project/historystate/executions.sqlite"),
    (db) =>
      db
        .prepare(
          "SELECT id, json_extract(record,'$.actor') AS actor, json_extract(record,'$.input_json') AS input FROM executions WHERE status='Completed' AND json_extract(record,'$.route')=? ORDER BY actor",
        )
        .all(route),
  );
  assert.deepEqual(
    inputs.map((r) => r.actor),
    actors,
  );
  const post = (path, token, body = {}) =>
    fetch(new URL(path, base), {
      method: "POST",
      redirect: "error",
      signal: AbortSignal.timeout(30000),
      headers: {
        Authorization: "Bearer " + token,
        "Content-Type": "application/json",
      },
      body: JSON.stringify(body),
    });
  const before = snapshot(root);
  for (const { id, actor, input } of inputs) {
    const auth = await post("/local-access-token", code(actor));
    assert.equal(auth.status, 200);
    const { access_token: token } = await auth.json();
    try {
      const path =
        "/invoke/" + process.env.FASTGENTIC_BROWSER_DEMO + "." + route;
      const original = JSON.parse(input);
      const replay = await post(path, token, original);
      assert.equal(replay.status, 200);
      const receipt = await replay.json();
      assert.equal(receipt.execution, id);
      assert.equal(receipt.status, "completed");
      const conflict = await post(path, token, {
        ...original,
        replay_conflict: true,
      });
      assert.equal(conflict.status, 422);
      assert.deepEqual(await conflict.json(), { error: "request rejected" });
    } finally {
      assert.equal((await post("/logout", token)).status, 200);
    }
    assert.equal(snapshot(root), before);
  }
  console.log(
    "Verified duplicate assignment receipts and unchanged ledgers",
    inputs.length,
  );
}
