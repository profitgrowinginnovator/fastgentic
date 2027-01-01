import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { test } from "node:test";
import guard from "./house-guard.cjs";

const plan = {
  source: "stock_available",
  target: "reservations",
  fields: ["tenant", "actor", "sku", "version", "operation", "token"],
  labels: [["reserve", "Reserved"]],
};
test("stock reservation binds the full tuple and returns only the current write", () => {
  const db = new DatabaseSync(":memory:");
  try {
    db.exec(`CREATE TABLE stock_available(tenant,actor,sku,version,operation,token);
    INSERT INTO stock_available VALUES('north','clerk','part',1,'reserve','ticket');
    CREATE TABLE reservations AS SELECT * FROM stock_available WHERE 0;`);
    const [check, apply, result] = guard(plan).map(({ text }) =>
      db.prepare(text),
    );
    const args = {
      1: "north",
      2: "clerk",
      3: "part",
      4: 1,
      5: "reserve",
      6: "ticket",
    };
    assert.equal(check.get(args).eligible, 1);
    assert.equal(apply.run(args).changes, 1);
    assert.equal(result.get(args).decision, "Reserved");
    for (const key of Object.keys(args)) {
      const wrong = { ...args, [key]: "other" };
      assert.equal(result.get(wrong).recorded, 0);
      assert.equal(check.get(wrong).eligible, 0);
      assert.equal(apply.run(wrong).changes, 0);
      assert.equal(result.get(args).recorded, 0);
    }
  } finally {
    db.close();
  }
});
test("plan mutations change grants and unsafe declarations fail closed", () => {
  for (const patch of [
    { source: "stock;--" },
    { target: "x.y" },
    { labels: [["a", "'"]] },
    { labels: [...plan.labels, ...plan.labels] },
    { fields: plan.fields.toReversed() },
    { where: "1" },
  ])
    assert.throws(() => guard({ ...plan, ...patch }));
  for (const patch of [
    { source: "other" },
    { labels: [["reserve", "Pending"]] },
  ])
    assert.notDeepEqual(
      guard({ ...plan, ...patch }).map((x) => x.name),
      guard(plan).map((x) => x.name),
    );
});
