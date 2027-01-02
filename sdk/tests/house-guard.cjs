// Offline fixture compiler. Bind ordered parameters and display labels to the
// provider permission. The provider still runs the write and receipt together.
const { createHash } = require("node:crypto");
const assert = require("node:assert/strict");

module.exports = function guard(plan) {
  const { source, target, fields, labels } = plan;
  assert.deepEqual(Object.keys(plan).sort(), [
    "fields",
    "labels",
    "source",
    "target",
  ]);
  assert(Array.isArray(fields) && fields.length === 6);
  assert.equal(new Set(fields).size, fields.length);
  assert.deepEqual(fields.slice(0, 2), ["tenant", "actor"]);
  assert(Array.isArray(labels) && labels.length && labels.length <= 64);
  for (const pair of labels) {
    assert(Array.isArray(pair) && pair.length === 2);
    assert(
      typeof pair[1] === "string" &&
        /^[A-Za-z][A-Za-z0-9 ]{0,95}$/.test(pair[1]),
    );
  }
  const events = labels.map(([key]) => key);
  assert.equal(new Set(events).size, events.length);
  for (const key of [source, target, ...fields, ...events])
    assert(typeof key === "string" && /^[a-z][a-z0-9_]{0,62}$/.test(key));
  const id = createHash("sha256")
    .update(JSON.stringify([source, target, fields, labels]))
    .digest("hex")
    .slice(0, 48);
  const columns = fields.join(",");
  const args = fields.map((field, i) => field + "=?" + (i + 1));
  const where = args.join(" AND ");
  const match = args.map((arg) => "d." + arg);
  const choices = labels
    .map(([key, value]) => "WHEN '" + key + "' THEN '" + value + "'")
    .join("\n          ");
  const sql = {
    check: `SELECT EXISTS (
 SELECT 1 FROM ${source}
 WHERE ${where}
) AS eligible,?1 AS tenant,?2 AS actor
`,
    apply: `INSERT INTO ${target}(${columns})
SELECT ${columns} FROM ${source}
WHERE ${where}
`,
    result: `SELECT changes()=1 AND d.${fields[4]} IS NOT NULL AS recorded,
       CASE d.${fields[4]} ${choices}
          ELSE 'Decision unavailable' END AS decision
FROM (SELECT 1) LEFT JOIN ${target} d
 ON changes()=1 AND ${match.slice(0, 3).join(" AND ")}
 AND ${match.slice(3).join(" AND ")}
`,
  };
  return Object.entries(sql).map(([step, text]) => ({
    step,
    name: "guard_" + step + "_" + id,
    text,
  }));
};
