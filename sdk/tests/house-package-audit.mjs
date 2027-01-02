import plans from "./house-record-plan.cjs";
// Read-only comparison of two locally built synthetic packages. Do not inspect
// live stores. Historical grants alone do not establish installed use.
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { readFileSync, readdirSync, lstatSync } from "node:fs";
import { join, relative, sep } from "node:path";
import statements from "./house-statements.cjs";

const [manual, assisted] = process.argv.slice(2);
const json = (path) => JSON.parse(readFileSync(path));
const root = "examples/house-buying";
const schemas = json("sdk/tests/fixtures/house-review/schemas.json");
const schema = (db) =>
  db
    .prepare(
      "SELECT type,name,tbl_name,sql FROM sqlite_schema ORDER BY type,name",
    )
    .all();
const expected = new DatabaseSync(":memory:");
try {
  assert.equal(new Set(schemas).size, schemas.length);
  for (const file of schemas) {
    assert.match(file, /^[a-z][a-z0-9_-]*(?:\/[a-z][a-z0-9_-]*)+$/);
    expected.exec(plans.lookup(root, file));
  }
  const inspect = (dir) => {
    const project = join(dir, "templates/project");
    const grants = json(join(project, "releases/sql.json")).manifest.max_grants;
    const files = statements(root, grants);
    assert.deepEqual(
      readdirSync(join(project, "statements")).sort(),
      [...files.keys()].sort(),
    );
    for (const [name, source] of files) {
      const file = join(project, "statements", name);
      assert(
        lstatSync(file).isFile() && readFileSync(file).equals(source),
        name,
      );
    }
    const seed = new DatabaseSync(join(dir, "seed.sqlite"), { readOnly: true });
    try {
      assert.deepEqual(schema(seed), schema(expected));
      for (const { type, name } of schema(seed)) {
        if (type !== "table") continue;
        assert.match(name, /^[a-z][a-z0-9_]*$/);
        assert.equal(
          seed.prepare('SELECT 1 FROM "' + name + '" LIMIT 1').get(),
          undefined,
          name,
        );
      }
    } finally {
      seed.close();
    }
    assert.equal(
      [...files.values()].filter(Buffer.isBuffer).length,
      files.size,
    );
    assert.equal(
      [...files.keys()].filter((name) => name.startsWith("guard_")).length,
      6,
    );
    return new Set(files.keys());
  };
  const a = inspect(manual),
    b = inspect(assisted);
  const web = (dir, name) => readFileSync(join(dir, "templates/web", name));
  assert(web(manual, "app.js").equals(web(assisted, "app.js")));
  function shell(dir) {
    const index = web(dir, "index.html").toString();
    const tag = '<script id="workspace-bindings" type="application/json">';
    const parts = index.split(tag);
    assert.equal(parts.length, 2);
    const end = parts[1].indexOf("</script>");
    assert(end > 0);
    return {
      shell: parts[0] + tag + parts[1].slice(end),
      bindings: JSON.parse(parts[1].slice(0, end)),
    };
  }
  const original = shell(manual),
    automated = shell(assisted);
  assert.equal(original.shell, automated.shell);
  const { simulation, workQueues, ...common } = automated.bindings;
  assert(simulation && Array.isArray(simulation.steps));
  assert.deepEqual(workQueues, ["@authorized"]);
  assert.deepEqual(
    common,
    original.bindings,
    "Shared workspace bindings changed",
  );
  assert.deepEqual([...a.difference(b)], []);
  assert.deepEqual(
    [...b.difference(a)],
    [
      plans
        .load(join(root, "portfolio"))
        .operations.get("document_publication_open").id + ".sql",
    ],
  );
  const retired = new Set(
    json("docs/evidence/pc15/migration.json").retired.map((r) => r.path),
  );
  const history = readFileSync("docs/evidence/pc07/legacy.tsv", "utf8")
    .trimEnd()
    .split("\n")
    .map((line) => line.split("\t")[0])
    .filter((path) => path.startsWith(root + "/") && path.endsWith(".sql"));
  assert.equal(history.length, 140);
  assert.equal(a.size, 32);
  assert.equal(b.size, 33);
  const names = new Map();
  for (const dir of ["portfolio", "signing", "signing/delivery", "clearance"])
    for (const [name, { id }] of plans.load(join(root, dir)).operations)
      names.set(dir + "/statements/" + name, id + ".sql");
  console.log("path\tmanual and assisted package status");
  for (const path of history.sort()) {
    const name = relative(root, path).split(sep).join("/");
    assert(retired.has(path), path);
    const op = name.slice(0, -4);
    const status = schemas.includes(op)
      ? "retired; migration in both"
      : a.has(names.get(op))
        ? "retired; plan in both"
        : b.has(names.get(op))
          ? "retired; assisted plan"
          : "retired";
    console.log(path + "\t" + status);
  }
} finally {
  expected.close();
}
