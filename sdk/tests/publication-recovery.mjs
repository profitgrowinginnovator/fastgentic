import { checkEntry } from "./house-warmup.mjs";
// Test-only independent operator and SDK clients. Never change a journal row directly.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  readFileSync,
  writeFileSync,
  readdirSync,
  statSync,
  mkdtempSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as delay } from "node:timers/promises";
import { FastgenticClient } from "../packages/client/dist/index.js";

const phase = process.argv[2];
assert.ok(["observe", "reconcile", "complete"].includes(phase));
const [root, host] = process.argv.slice(3).map((p) => resolve(p));
const dir = join(root, "project");
const tmp = mkdtempSync(join(root, "operator-"));
const read = (p) => JSON.parse(readFileSync(join(dir, p)));
const sha = (b) => createHash("sha256").update(b).digest("hex");
const bytes = (x) => Buffer.from(JSON.stringify(x));
const id = readFileSync(join(root, "execution"), "utf8").trim();
function gateway() {
  const url = readFileSync(join(root, "url"), "utf8").trim();
  assert.equal(new URL(url).hostname, "127.0.0.1");
  const invitation = read("test-invitations.json")[principal];
  return new FastgenticClient({
    endpoint: url,
    allowLocalHttp: true,
    getAccessToken: async () => {
      const res = await fetch(url + "/local-access-token", {
        method: "POST",
        headers: {
          Authorization: "Bearer " + invitation,
          "Content-Type": "application/json",
        },
        body: "{}",
      });
      assert.equal(res.status, 200);
      return (await res.json()).access_token;
    },
  });
}
const principal = "buyer_conveyancer";
const db = new DatabaseSync(join(dir, "state/executions.sqlite"), {
  readOnly: true,
});
const business = new DatabaseSync(join(dir, "sql/business.sqlite"), {
  readOnly: true,
});
const record = () =>
  JSON.parse(
    db.prepare("SELECT record FROM executions WHERE id=?").get(id).record,
  );
const effect = () =>
  db
    .prepare("SELECT * FROM effects WHERE execution=? AND target='pmd_render'")
    .get(id);
const { pmd_sha256, document_id, case_id, revision } = read(
  "publish-request.json",
);
const count = () =>
  business
    .prepare(
      "SELECT count(*) AS n FROM matter_publication_receipt WHERE case_id=? AND document_id=?",
    )
    .get(case_id, document_id).n;
const files = join(dir, "publications");
const snapshot = () =>
  readdirSync(files)
    .sort()
    .map((f) => [
      f,
      statSync(join(files, f)).mtimeMs,
      sha(readFileSync(join(files, f))),
    ]);
const checkpoint = join(root, "snapshot.json");
if (phase === "observe")
  writeFileSync(checkpoint, bytes(snapshot()), { flag: "wx" });
const before = JSON.parse(readFileSync(checkpoint));
assert.equal(count(), 0);
const source = readFileSync(join(dir, "incoming", pmd_sha256));
assert.equal(sha(source), pmd_sha256);
const request = {
  byte_count: source.length,
  pmd_sha256,
  record_manifest: true,
};
const cfg = read("deployment.json");
const { route, contract, identity } = cfg.execution_store;
delete cfg.execution_store;
cfg.routes = { pmd_render: cfg.routes.pmd_render, [route]: cfg.routes[route] };
const control = join(tmp, "control.json");
function run(actor, target, version, input, error) {
  const offline = { ...cfg, routes: { [target]: cfg.routes[target] } };
  if (target === route) delete offline.infrastructure_fuel;
  writeFileSync(control, bytes(offline), { mode: 0o600 });
  const path = join(tmp, "input.json");
  writeFileSync(path, bytes(input), { mode: 0o600 });
  const result = spawnSync(
    host,
    ["run", control, actor, target, version, path],
    { timeout: 360000 },
  );
  if (result.error) throw result.error;
  if (error) {
    assert.notEqual(result.status, 0);
    assert.match(result.stderr.toString(), error);
    return;
  }
  assert.equal(result.status, 0, result.stderr.toString());
  return result.stdout.subarray(0, -1);
}
const renderer = "fastgentic.pmd-render@1";
const original = record();
assert.equal(original.actor, cfg.identities[principal].actor);
assert.equal(original.tenant, cfg.identities[principal].tenant);
assert.equal(
  effect().input_digest,
  sha(bytes(["pmd_render", renderer, [...bytes(request)]])),
);
if (phase !== "complete") {
  if (phase === "observe") {
    assert.equal(effect().state, "intent");
    const wait = original.lease_until - Date.now() + 200;
    assert.ok(wait < 300000);
    if (wait > 0) await delay(wait);
    await gateway().resume(id, undefined, original.revision);
  }
  assert.equal(record().status, "waiting");
  assert.equal(record().subscription, "effects");
  assert.equal(effect().state, "unknown");
  assert.equal(count(), 0);
  assert.deepEqual(snapshot(), before);
  console.log("Stopped at unknown renderer effect without replay");
}
if (phase === "reconcile") {
  const manifest = run(principal, "pmd_render", renderer, {
    ...request,
    recover: true,
  });
  const assets = JSON.parse(JSON.parse(manifest).artifacts);
  assert.deepEqual(assets.map((a) => a.format).sort(), [
    "html",
    "page",
    "pdf",
    "pmd",
  ]);
  for (const asset of assets) {
    const file = readFileSync(join(files, asset.digest));
    assert.equal(file.length, asset.bytes);
    assert.equal(sha(file), asset.digest);
  }
  const { input_digest, effect_id } = effect();
  const resolution = {
    op: "reconcile",
    id,
    effect_id,
    input_digest,
    result_json: JSON.stringify({ completed: [...manifest] }),
    attestation: sha(manifest),
  };
  run(identity, route, contract, resolution, /denied/i);
  run(
    "reconciler",
    route,
    contract,
    { ...resolution, input_digest: "0".repeat(64) },
    /conflict/i,
  );
  assert.equal(effect().state, "unknown");
  const state = JSON.parse(
    run("reconciler", route, contract, resolution),
  ).value;
  assert.equal(state.status, "runnable");
  run("reconciler", route, contract, resolution, /conflict/i);
}
if (phase === "complete") {
  let state = record();
  assert.equal(state.status, "runnable");
  await checkEntry(
    readFileSync(join(root, "url"), "utf8").trim(),
    read("test-invitations.json")[principal],
  );
  const client = gateway();
  assert.equal(
    JSON.parse(effect().resolved_by).actor,
    cfg.identities.reconciler.actor,
  );
  const recovered = Buffer.from(JSON.parse(effect().receipt).completed);
  assert.equal(JSON.parse(effect().resolved_by).attestation, sha(recovered));
  assert.equal(
    db
      .prepare(
        "SELECT count(*) AS n FROM outbox WHERE tenant=? AND json_extract(payload,'$.execution')=? AND json_extract(payload,'$.kind')='effect-reconciled'",
      )
      .get(original.tenant, id).n,
    1,
  );
  for (let step = 0; state.status === "runnable" && step < 8; step++)
    state = await client.resume(id, undefined, state.revision);
  assert.equal(state.status, "completed");
  assert.deepEqual(JSON.parse(state.output_json), {
    document_id,
    revision,
    pmd_sha256,
  });
  assert.equal(count(), 1);
  const expected = JSON.parse(JSON.parse(recovered).artifacts);
  const published = business
    .prepare(
      "SELECT format,page,digest,bytes FROM matter_document_asset WHERE case_id=? AND document_id=? AND revision=?",
    )
    .all(case_id, document_id, revision);
  for (const item of expected)
    assert.ok(
      published.some(
        (asset) =>
          asset.format === item.format &&
          asset.page === item.page &&
          asset.bytes === item.bytes &&
          asset.digest === item.digest,
      ),
    );
  assert.deepEqual(snapshot(), before);
  assert.equal(
    business
      .prepare(
        "SELECT count(*) AS n FROM matter_document_asset WHERE case_id=? AND document_id=? AND revision=?",
      )
      .get(case_id, document_id, revision).n,
    4,
  );
  console.log(
    "Independent verified recovery, denied unauthorised, mismatched and duplicate reconciliation, one publication",
    id,
  );
}
db.close();
business.close();
