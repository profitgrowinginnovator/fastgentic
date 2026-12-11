// Exercise a fresh buyer-firm deployment with separate native processes per operation.
import { DatabaseSync } from "node:sqlite";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { startLegalModel } from "./model.mjs";
import { root, native, read, release, write } from "../../travel/runtime.mjs";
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
  await startLegalModel(procs);
  const expired = await run("engine", "review", { ...input, deadline: 1 });
  assert.equal(expired.status, "failed");
  assert.equal(expired.failure, "timeout");
  const change = (revision, op) => ({
    task: "transfer",
    revision,
    original,
    action: { op },
  });
  assert.equal(
    (await act("reviewer", { task: "transfer", revision: 0 })).revision,
    1,
  );
  assert.equal(
    (await act("reviewer", change(1, "escalate"))).phase,
    "escalated",
  );
  assert.equal((await act("supervisor", change(2, "release"))).revision, 3);
  assert.equal(
    (await act("peer", { task: "transfer", revision: 3 })).revision,
    4,
  );
  await assert.rejects(act("reviewer", change(4, "open")), /denied/i);
  await act("supervisor", change(4, "release"));
  const waiting = await run("engine", "review", input);
  assert.equal(
    waiting.subscription,
    "review-" + case_id,
    JSON.stringify(waiting),
  );
  const task = waiting.execution;
  const directory = new DatabaseSync(
    join(project, ".fastgentic/fixture/workforce/workforce.db"),
  );
  try {
    directory
      .prepare("UPDATE worker SET firm=? WHERE actor='reviewer'")
      .run("other-firm");
    await assert.rejects(act("reviewer", { task, revision: 0 }), /denied/i);
    directory
      .prepare("UPDATE worker SET firm=? WHERE actor='reviewer'")
      .run("willow-buyer-firm");
    directory
      .prepare("DELETE FROM clearance WHERE actor='reviewer' AND case_id=?")
      .run(case_id);
    await assert.rejects(act("reviewer", { task, revision: 0 }), /denied/i);
    directory
      .prepare("INSERT INTO clearance VALUES ('acme','reviewer',?)")
      .run(case_id);
  } finally {
    directory.close();
  }
  assert.equal((await act("reviewer", { task, revision: 0 })).revision, 1);
  await assert.rejects(act("peer", { task, revision: 0 }), /denied/i);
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
            "Please provide the building completion certificate for the rear extension.",
            "Please provide the written consent required by the title covenant.",
            ...(process.argv[3] ? [read(process.argv[3]).enquiry.text] : []),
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
  if (process.argv[2])
    write(process.argv[2], {
      case_id,
      task,
      original,
      reviewed,
      enquiries: receipt.outstanding_enquiries,
      peer: receipt.peer,
      reviewer: receipt.reviewer,
      research: separate.execution,
      child,
    });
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
