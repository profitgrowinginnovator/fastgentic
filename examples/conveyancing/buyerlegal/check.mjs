// Exercise a fresh buyer-firm deployment with separate native processes per operation.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import {
  root,
  assets,
  native,
  read,
  release,
  write,
} from "../../travel/runtime.mjs";
import { services } from "../../services.mjs";
process.umask(0o077);
const work = mkdtempSync(join(tmpdir(), "fg-buyerlegal-")),
  project = join(work, "buyer"),
  procs = services();
try {
  execFileSync(
    process.execPath,
    [join(root, "examples/prepare.mjs"), "buyerlegal", project],
    { timeout: 180000 },
  );
  const durable = join(project, "deployment.json"),
    direct = join(work, "direct.json");
  const config = read(durable);
  delete config.execution_store;
  write(direct, config);
  const input = read(join(project, "input.json")),
    { case_id, original } = input;
  const { reviewed } = read(
    join(root, "examples/conveyancing/buyerlegal/documents/editor.json"),
  );
  const host = (...args) => native(join(release(), "fastgentic-host"), args);
  const payload = (o) => {
    const p = join(work, "request.json");
    write(p, o);
    return p;
  };
  const run = (actor, name, request) =>
    host(
      "run",
      durable,
      actor,
      name,
      "buyerlegal." + name + "@1",
      payload(request),
    );
  const act = (actor, request) =>
    host(
      "run",
      direct,
      actor,
      "workforce",
      "workforce.claim@1",
      payload(request),
    );
  const addr = "127.0.0.1:49273";
  const model = await procs.launch("ollama", ["serve"], {
    stdio: "ignore",
    env: {
      ...process.env,
      OLLAMA_HOST: addr,
      OLLAMA_MODELS: join(assets, "pr-07/embedding-models"),
      OLLAMA_NO_CLOUD: "1",
    },
  });
  for (let i = 0; ; i++) {
    if (model.exitCode !== null || i > 100)
      throw Error("Local model failed to start");
    try {
      if (
        (
          await fetch("http://" + addr + "/api/tags", {
            signal: AbortSignal.timeout(500),
          })
        ).ok
      )
        break;
    } catch {}
    await delay(150);
  }
  const warm = await fetch("http://" + addr + "/api/generate", {
    method: "POST",
    body: JSON.stringify({
      model: "gemma3:latest",
      prompt: "",
      stream: false,
      keep_alive: "10m",
    }),
    signal: AbortSignal.timeout(180000),
  });
  assert.equal((await warm.json()).done, true);
  const waiting = await run("engine", "review", input);
  assert.equal(
    waiting.subscription,
    "review-" + case_id,
    JSON.stringify(waiting),
  );
  const task = waiting.execution;
  assert.equal((await act("reviewer", { task, revision: 0 })).revision, 1);
  const research = () =>
    run("reviewer", "research", { task, case_id, original, revision: 1 });
  const cancelled = await research();
  assert.equal(cancelled.status, "waiting", JSON.stringify(cancelled));
  assert.equal(
    (
      await host(
        "cancel",
        durable,
        "reviewer",
        cancelled.execution,
        String(cancelled.revision),
      )
    ).status,
    "cancelled",
  );
  const separate = await research();
  assert.match(separate.subscription, /^child:/);
  const child = separate.subscription.slice(6);
  const result = await host("resume", durable, "reviewer", child);
  assert.equal(result.status, "completed", JSON.stringify(result));
  assert.equal(
    (await host("resume", durable, "reviewer", separate.execution)).status,
    "completed",
  );
  assert.equal(
    (await act("editor", { op: "import_review", case_id, task })).reviewed,
    reviewed,
  );
  const review = (revision, op, fields = {}) => ({
    task,
    revision,
    original,
    action: { op, ...fields },
  });
  assert.equal(
    (
      await act(
        "reviewer",
        review(2, "draft", {
          findings: "Inspection clause amended to fifteen working days.",
          outstanding_enquiries: [
            "Has the seller accepted the amended period?",
          ],
        }),
      )
    ).revision,
    3,
  );
  await assert.rejects(
    act("reviewer", review(3, "submit", { reviewed: original })),
    /conflict|denied|incompatible/i,
  );
  assert.equal(
    (await act("reviewer", review(3, "submit", { reviewed }))).phase,
    "submitted",
  );
  await assert.rejects(
    act("reviewer", review(4, "peer_approve", { reviewed })),
    /denied/i,
  );
  assert.equal(
    (await act("peer", review(4, "peer_approve", { reviewed }))).phase,
    "completed",
  );
  const event = [
    "deliver",
    durable,
    "notify",
    task,
    String(waiting.revision),
    waiting.subscription,
    "completion-1",
    payload({}),
  ];
  const delivered = await host(...event);
  assert.deepEqual(await host(...event), delivered);
  const end = await host("resume", durable, "engine", task);
  assert.equal(end.status, "completed", JSON.stringify(end));
  const receipt = JSON.parse(end.output_json);
  assert.deepEqual(
    [receipt.reviewer, receipt.peer, receipt.original, receipt.reviewed],
    ["reviewer", "peer", original, reviewed],
  );
  console.log(
    JSON.stringify({
      task,
      cancelled: cancelled.execution,
      research: separate.execution,
      child,
      original,
      reviewed,
      status: end.status,
    }),
  );
} finally {
  await procs.close();
  rmSync(work, { recursive: true, force: true });
}
