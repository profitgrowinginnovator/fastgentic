import plans from "./house-record-plan.cjs";
// The production factory only consumes typed rows. Run historical SQL in
// memory as an independent reference for the two public sale templates.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");

test("fresh enrolment preserves the pending offer without pre-authorizing effects", () => {
  const proposal = JSON.parse(read("fixtures/house-review/proposal.json"));
  const { offer } = proposal;
  assert.equal(offer.status, "proposed");
  assert.notEqual(proposal.author, proposal.peer);
  assert.deepEqual(
    proposal.documents.map((d) => d.format),
    ["docx", "pmd"],
  );
  const batches = JSON.parse(read("fixtures/house-review/enrolment.json"));
  assert.deepEqual(
    batches.map((b) => b.table),
    ["participant", "settlement", "clearance_plan"],
  );
  const [plan] = batches[2].rows;
  assert.equal(plan.tenant, proposal.tenant);
  assert.equal(plan.case_id, offer.case_id);
  assert.equal(plan.revision, offer.revision);
  assert.equal(plan.price, offer.price_pence);
  for (const { format, task } of proposal.documents)
    assert.equal(plan[format], task);
  const db = new DatabaseSync(":memory:");
  try {
    for (const name of [
      "coordinator/schema",
      "portfolio/membership",
      "portfolio/settlement-tasks",
      "signing/assignments",
      "signing/delivery/schema",
      "clearance/schema",
    ]) {
      db.exec(
        plans.lookup(
          new URL("../../examples/house-buying/", import.meta.url),
          name,
        ),
      );
    }
    db.exec("INSERT INTO sale VALUES('CASE-01','Title','Street',63500000)");
    db.exec(
      "INSERT INTO offer(case_id,revision,price_pence,status) VALUES('CASE-01',2,62500000,'proposed')",
    );
    assert.deepEqual(
      {
        ...db
          .prepare(
            "SELECT case_id,revision,price_pence,status FROM offer WHERE revision=2",
          )
          .get(),
      },
      offer,
    );
    for (const format of ["docx", "pmd"]) {
      db.prepare(
        "INSERT INTO signature_assignment VALUES(?,'local','CASE-01',2,'buyer_conveyancer','seller_conveyancer','Contract review',?,?,?,?,0)",
      ).run(format + "-review-001", format, "a".repeat(64), "b".repeat(64), 0);
    }
    db.exec(read("fixtures/house-review/plan.sql"));
    for (const { table, rows } of batches) {
      const expected = db
        .prepare("SELECT * FROM " + table + " ORDER BY rowid")
        .all()
        .map((row) => ({ ...row }));
      assert.deepEqual(rows, expected, table);
    }
    assert.equal(
      db.prepare("SELECT status FROM offer WHERE revision=2").get().status,
      "proposed",
    );
    for (const table of [
      "completion_event",
      "signature_receipt",
      "delivery_receipt",
      "clearance_decision",
    ]) {
      assert.equal(
        db.prepare("SELECT count(*) AS n FROM " + table).get().n,
        0,
        table,
      );
    }
  } finally {
    db.close();
  }
});

test("both sale policies use one ordered schema without seeded business data", () => {
  const schema = JSON.parse(read("fixtures/house-review/schemas.json"));
  assert.equal(schema.length, new Set(schema).size);
  const db = new DatabaseSync(":memory:");
  try {
    db.exec("PRAGMA foreign_keys=ON");
    for (const file of schema) {
      assert.match(file, /^[a-z][a-z0-9_-]*(?:\/[a-z][a-z0-9_-]*)+$/);
      db.exec(
        plans.lookup(
          new URL("../../examples/house-buying/", import.meta.url),
          file,
        ),
      );
    }
    const tables = db
      .prepare("SELECT name FROM sqlite_schema WHERE type='table'")
      .all();
    assert(tables.some(({ name }) => name === "signature_assignment"));
    assert(tables.some(({ name }) => name === "clearance_decision"));
    for (const { name } of tables) {
      assert.match(name, /^[a-z][a-z0-9_]*$/);
      assert.equal(
        db.prepare('SELECT 1 FROM "' + name + '" LIMIT 1').get(),
        undefined,
        name,
      );
    }
    assert.deepEqual(db.prepare("PRAGMA foreign_key_check").all(), []);
    for (const { name } of db
      .prepare("SELECT name FROM sqlite_schema WHERE type='view'")
      .all()) {
      assert.match(name, /^[a-z][a-z0-9_]*$/);
      db.prepare('SELECT * FROM "' + name + '" LIMIT 0');
    }
  } finally {
    db.close();
  }
});

test("the enrolled prompt contains a source reference and no copied evidence", async () => {
  const {
    default: { passageInput },
  } = await import("./house-activation-fixture.cjs");
  const { createHash } = await import("node:crypto");
  const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
  const text = "Private £25,000 gift.\nNo repayment.";
  const prefix = "Does this match?\nPassage from File, revision 2:\n";
  const bytes = Buffer.from("§ Document\n" + text + "\nEnd");
  for (const submitted of [false, true]) {
    const header = submitted ? "Does this match?\n" : prefix;
    const prompt = header + text;
    const bind = (data, pin = hash(data)) =>
      passageInput(prompt, pin, data, submitted);
    assert.deepEqual(bind(bytes), {
      input: { prompt: header },
      passage: {
        field: "prompt",
        offset: Buffer.byteLength("§ Document\n"),
        length: Buffer.byteLength(text),
        sha256: hash(text),
      },
    });
    assert.throws(() => bind(bytes, hash("stale")), /evidence passage/);
    assert.throws(() => bind(Buffer.from("other")), /evidence passage/);
    assert.throws(
      () => bind(Buffer.concat([bytes, bytes])),
      /evidence passage/,
    );
    assert.throws(
      () => passageInput(header, hash(bytes), bytes, submitted),
      /evidence passage/,
    );
  }
});

test("workspace generation exposes only opt-in exports and retains extra scope checks", async () => {
  const { default: bind } = await import("./house-workspace-bindings.cjs");
  const deployment = {
    identities: { clerk: { actor: "clerk" } },
    routes: Object.fromEntries(
      ["reserve", "confirm", "view", "open", "save"].map((name) => [
        name,
        { infrastructure: false },
      ]),
    ),
  };
  const app = {
    application_id: "inventory",
    exports: { reserve: {}, confirm: {} },
    capabilities: Object.fromEntries(
      Object.keys(deployment.routes).map((name) => [name, {}]),
    ),
  };
  const browser = {
    actor: "clerk",
    expose: [{ name: "inventory.reserve", require: "invoke:confirm" }],
    documents: {
      read: "inventory.view",
      revision: { authorize: "inventory.open", record: "inventory.save" },
    },
  };
  const build = () => bind(deployment, [app], browser);
  assert.deepEqual(build().public, {
    "inventory.reserve": ["reserve", "inventory.reserve@1", "invoke:confirm"],
  });
  assert.deepEqual(build().artifact_upload.revision.authorize, [
    "open",
    "inventory.open@1",
  ]);
  assert.throws(() => bind(deployment, [app, app], browser));
  assert.throws(() => bind(deployment, [app], browser, undefined, browser));
  for (const invalid of [
    { name: "inventory.open" },
    { name: "missing.reserve" },
    { name: "inventory.unknown" },
    { name: "inventory.reserve", require: "invoke:unknown" },
    { name: "inventory.reserve", require: "fs:private" },
  ])
    assert.throws(() =>
      bind(deployment, [app], { ...browser, expose: [invalid] }),
    );
  deployment.routes.reserve.infrastructure = true;
  assert.throws(build);
});

test("fresh installations derive workspace routes without a prepared profile", () => {
  const inputs = JSON.parse(read("fixtures/house-review/bindings.json"));
  const sample = JSON.parse(read("fixtures/house-review/portfolio.json"));
  assert(!Object.hasOwn(inputs, "profile"));
  assert(!Object.hasOwn(sample, "profile"));
  assert.deepEqual(
    inputs.browser.expose.filter((x) => x.require),
    [
      {
        name: "receipt_delivery.delivery_pair",
        require: "invoke:accept_delivery",
      },
    ],
  );
  assert.equal(sample.expose[0].name, "matter_portfolio.review");
});
