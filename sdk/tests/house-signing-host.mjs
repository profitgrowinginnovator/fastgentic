import plans from "./house-record-plan.cjs";
// Offline qualification only. Each operation starts a new trusted local host.
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { readFileSync, writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import assert from "node:assert/strict";
import { verifyReceipt } from "./house-signature-proofs.mjs";
const [host, cwd, publicFile] = process.argv.slice(2);
const assignments = JSON.parse(readFileSync(publicFile, "utf8"));
assert.deepEqual(assignments.map((a) => a.subject.format).sort(), [
  "docx",
  "pmd",
]);
const query = plans.lookup(new URL("../../examples/house-buying/",import.meta.url),"signing/statements/signature_tasks");
function read(sql, ...params) {
  const db = new DatabaseSync(join(cwd, "sql-data/business.sqlite"), {
    readOnly: true,
  });
  try {
    return db.prepare(sql).get(...params);
  } finally {
    db.close();
  }
}
for (const a of assignments) {
  let first;
  for (const side of ["author", "peer"]) {
    const actor = a[side],
      choice = side === "peer" ? "countersign" : "sign",
      route = choice + "_revision";
    const row = read(query, a.tenant, actor, a.subject.resource);
    const input = JSON.parse(
      side === "peer" ? row.counter_task : row.sign_task,
    );
    assert.deepEqual(JSON.parse(input.subject), a.subject);
    function invoke(op, args, payload) {
      const file = join(cwd, randomUUID() + ".json");
      if (payload)
        writeFileSync(file, JSON.stringify(payload), {
          flag: "wx",
          mode: 0o600,
        });
      try {
        const out = JSON.parse(
          execFileSync(
            host,
            [op, "deployment.json", actor, ...args, ...(payload ? [file] : [])],
            {
              cwd,
              encoding: "utf8",
              stdio: ["ignore", "pipe", "inherit"],
              timeout: 180000,
            },
          ),
        );
        console.log(
          a.subject.format,
          choice,
          out.execution,
          out.status,
          out.revision,
          out.failure,
        );
        return out;
      } finally {
        if (payload) unlinkSync(file);
      }
    }
    function settle(r) {
      for (let i = 0; i < 10 && r.status === "runnable"; i++)
        r = invoke("resume", [r.execution]);
      return r;
    }
    const wait = settle(
      invoke("run", [route, "document_signing." + route + "@1"], input),
    );
    assert.equal(wait.status, "waiting");
    assert.equal(wait.subscription, choice);
    const done = settle(
      invoke(
        "deliver",
        [wait.execution, String(wait.revision), choice, randomUUID()],
        { choice },
      ),
    );
    assert.equal(done.status, "completed");
    const receipt = read(
      "SELECT proof,digest FROM signature_receipt WHERE task=? AND actor=?",
      input.task,
      actor,
    );
    assert.equal(JSON.parse(done.output_json).digest, receipt.digest);
    verifyReceipt(a, side, receipt, first);
    first = receipt;
    console.log("verified", receipt.digest);
  }
}
