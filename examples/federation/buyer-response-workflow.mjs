// The buyer stores only a reference to evidence the seller has authorised for this review.
import { copyFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { recordInstaller } from "../house-buying/portal/record-installer.mjs";
import { assets, read, write } from "../travel/runtime.mjs";

export function installResponseWorkflow(work, app, registry) {
  // Human choice support ships with the qualified travel records runtime and validator.
  for (const file of [
    "flow-runtime.wasm",
    "flow.extension.json",
    "sor-runtime.wasm",
    "sor.extension.json",
    "validate-records.wasm",
  ])
    copyFileSync(join(assets, "pr-15/registry", file), join(registry, file));
  mkdirSync(join(work, "statements"));
  mkdirSync(join(work, "sql"));
  const db = new DatabaseSync(join(work, "sql/business.sqlite"));
  try {
    db.exec(`CREATE TABLE evidence_review (
      case_id TEXT NOT NULL, subject TEXT NOT NULL, review_task TEXT NOT NULL, revision INTEGER NOT NULL CHECK(revision>0),
      response_id TEXT UNIQUE, evidence TEXT CHECK(length(evidence)=64 AND evidence NOT GLOB '*[^0-9a-f]*'),
      reason TEXT CHECK(length(trim(reason)) BETWEEN 1 AND 512),
      decision TEXT CHECK(decision IN ('accept','reopen')),
      execution TEXT UNIQUE, event_revision INTEGER CHECK(event_revision>0),
      delivered INTEGER NOT NULL DEFAULT 0 CHECK(delivered IN (0,1)),
      cancelled INTEGER NOT NULL DEFAULT 0 CHECK(cancelled IN (0,1)),
      PRIMARY KEY(case_id,subject,review_task,revision)
    ) STRICT; PRAGMA user_version=1;`);
  } finally {
    db.close();
  }
  const types = {
    case_id: "text",
    subject: "text",
    review_task: "text",
    revision: "integer",
    response_id: "text",
    evidence: "text",
    reason: "text",
    decision: "text",
    arrival: "text",
  };
  const key = ["case_id", "subject", "review_task", "revision"];
  const response = [...key, "response_id", "evidence", "reason"];
  const where = "case_id=?1 AND subject=?2 AND review_task=?3 AND revision=?4";
  const records = recordInstaller(
    work,
    app,
    "evidence_review",
    "case_id",
    types,
  );
  records("expect_evidence", key, key, [
    [
      "write",
      `INSERT INTO evidence_review(case_id,subject,review_task,revision)
      SELECT ?1,?2,?3,?4 WHERE ?4=3 OR EXISTS(SELECT 1 FROM evidence_review WHERE case_id=?1 AND subject=?2 AND review_task=?3 AND revision=?4-3 AND decision='reopen')
      ON CONFLICT DO NOTHING`,
    ],
    [
      "read",
      `SELECT case_id,subject,review_task,revision FROM evidence_review WHERE ${where} AND decision IS NULL`,
    ],
  ]);
  records("receive_evidence", response, response, [
    [
      "write",
      `UPDATE evidence_review SET response_id=?5,evidence=?6,reason=?7 WHERE ${where} AND execution IS NOT NULL AND cancelled=0 AND response_id IS NULL AND decision IS NULL`,
    ],
    [
      "read",
      `SELECT case_id,subject,review_task,revision,response_id,evidence,reason FROM evidence_review WHERE ${where} AND response_id=?5 AND evidence=?6 AND reason=?7`,
    ],
  ]);
  records("read_evidence", key, response, [
    [
      "read",
      `SELECT case_id,subject,review_task,revision,response_id,evidence,reason FROM evidence_review WHERE ${where} AND response_id IS NOT NULL`,
    ],
  ]);
  const decision = [...response, "decision"];
  records("decide_evidence", decision, decision, [
    [
      "write",
      `UPDATE evidence_review SET decision=?8 WHERE ${where} AND response_id=?5 AND evidence=?6 AND reason=?7 AND decision IS NULL AND cancelled=0`,
    ],
    [
      "read",
      `SELECT case_id,subject,review_task,revision,response_id,evidence,reason,decision FROM evidence_review WHERE ${where} AND response_id=?5 AND evidence=?6 AND reason=?7 AND decision=?8`,
    ],
  ]);
  const map = (keys) => Object.fromEntries(keys.map((key) => [key, key]));
  const call = (target, inputs, outputs) => ({
    op: "call",
    target,
    contract: "buyerlegal." + target + "@1",
    input: map(inputs),
    output: map(outputs),
  });
  const choose = (assignee, subscription, choices, into) => ({
    op: "human_choice",
    assignee,
    subscription,
    choices,
    into,
    timeout_ms: 3600000,
  });
  const prompt = [...response, "execution", "event_revision"];
  const publish = recordInstaller(work, app, "evidence_review", "case_id", {
    ...types,
    execution: "text",
    event_revision: "integer",
  });
  publish("publish_evidence_review", prompt, prompt, [
    [
      "write",
      `UPDATE evidence_review SET execution=?8,event_revision=?9 WHERE ${where} AND response_id=?5 AND evidence=?6 AND reason=?7 AND decision IS NULL AND execution=?8 AND event_revision IS NULL AND cancelled=0`,
    ],
    [
      "read",
      `SELECT case_id,subject,review_task,revision,response_id,evidence,reason,execution,event_revision FROM evidence_review WHERE ${where} AND response_id=?5 AND evidence=?6 AND reason=?7 AND execution=?8 AND event_revision=?9 AND decision IS NULL`,
    ],
  ]);
  publish("pending_evidence", ["case_id"], prompt, [
    [
      "read",
      `SELECT case_id,subject,review_task,revision,response_id,evidence,reason,execution,event_revision FROM evidence_review WHERE case_id=?1 AND event_revision IS NOT NULL AND decision IS NULL AND cancelled=0 ORDER BY review_task,subject,revision LIMIT 1`,
    ],
  ]);
  const owned = [...key, "execution"];
  const ownedRow =
    "SELECT case_id,subject,review_task,revision,execution FROM evidence_review WHERE " +
    where +
    " AND execution=?5";
  publish("bind_evidence_review", owned, owned, [
    [
      "write",
      "UPDATE evidence_review SET execution=?5 WHERE " +
        where +
        " AND execution IS NULL AND decision IS NULL AND cancelled=0",
    ],
    ["read", ownedRow + " AND cancelled=0"],
  ]);
  publish("cancel_evidence_review", owned, owned, [
    [
      "write",
      "UPDATE evidence_review SET cancelled=1 WHERE " +
        where +
        " AND execution=?5 AND decision IS NULL",
    ],
    ["read", ownedRow + " AND cancelled=1"],
  ]);
  const ack = [...key, "execution", "response_id", "decision"];
  const match =
    where +
    " AND execution=?5 AND response_id=?6 AND decision=?7 AND cancelled=0";
  publish("ack_evidence_decision", ack, ack, [
    ["write", "UPDATE evidence_review SET delivered=1 WHERE " + match],
    [
      "read",
      "SELECT case_id,subject,review_task,revision,execution,response_id,decision FROM evidence_review WHERE " +
        match +
        " AND delivered=1",
    ],
  ]);
  const targets = ["expect_evidence", "read_evidence", "decide_evidence"];
  app.capabilities.review_evidence = {
    kind: "fastgentic.flow@1",
    permissions: [
      ...new Set(
        targets.flatMap((t) => [
          "invoke:" + t,
          ...app.capabilities[t].permissions,
        ]),
      ),
    ].sort(),
    config: {
      fields: types,
      inputs: key,
      steps: [
        call("expect_evidence", key, []),
        choose(
          "response_notifier",
          "evidence_arrived",
          ["received"],
          "arrival",
        ),
        call("read_evidence", key, ["response_id", "evidence", "reason"]),
        choose(
          "reviewer",
          "evidence_decision",
          ["accept", "reopen"],
          "decision",
        ),
        call("decide_evidence", decision, []),
      ],
      outputs: map(decision),
    },
  };
  for (const name of ["sor", "flow"]) {
    const path = join(registry, name + ".extension.json");
    const manifest = read(path);
    manifest.permissions = [
      ...new Set([
        ...manifest.permissions,
        ...Object.values(app.capabilities)
          .filter((c) => c.kind === "fastgentic." + name + "@1")
          .flatMap((c) => c.permissions),
      ]),
    ].sort();
    write(path, manifest);
  }
  return [
    ...targets,
    "receive_evidence",
    "review_evidence",
    "publish_evidence_review",
    "pending_evidence",
    "bind_evidence_review",
    "cancel_evidence_review",
    "ack_evidence_decision",
  ];
}
