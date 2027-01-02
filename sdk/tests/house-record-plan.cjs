// Offline, trusted fixture authoring only. Each provider permission names a
// compiled operation, never an arbitrary query or a runtime supplied plan.
const assert = require("node:assert/strict");
const { createHash } = require("node:crypto");
const {
  readFileSync,
  lstatSync,
  unlinkSync,
  mkdirSync,
  writeFileSync,
} = require("node:fs");
const { join } = require("node:path");
const functions =
  "length changes printf count sum json_object date unixepoch min coalesce json_group_object max json_valid json_type json_array_length json_extract json_each json_array json_group_array trim upper";
const operators = [
  "or",
  "and",
  "=",
  "<>",
  "<",
  ">",
  "<=",
  ">=",
  "is",
  "is not",
  "glob",
  "not glob",
  "+",
  "-",
  "*",
  "/",
  "%",
  "||",
  "between",
  "not between",
  "in",
  "not in",
];
function ident(s) {
  assert.match(s, /^[A-Za-z_][A-Za-z_0-9]{0,63}$/);
  return s;
}
function allowed(value, values) {
  assert.equal(typeof value, "string");
  assert(values.split(" ").includes(value.toLowerCase()), value);
  return value.toUpperCase();
}
function keys(o, names) {
  assert(o && typeof o === "object" && !Array.isArray(o));
  const valid = names.split(" ");
  for (const name of Object.keys(o))
    assert(valid.includes(name), "Unrecognized plan property " + name);
}
function map(items, fn, separator = ",") {
  assert(Array.isArray(items) && items.length > 0 && items.length <= 512);
  return items.map((item) => fn(item)).join(separator);
}
function cols(names) {
  return "(" + map(names, ident) + ")";
}
function clause(obj, k, keyword, fn) {
  return Object.hasOwn(obj, k) ? " " + keyword + " " + fn(obj[k]) : "";
}
function alias(x) {
  assert(!(x.as && x.alias));
  return x.alias ? " " + ident(x.alias) : clause(x, "as", "AS", ident);
}
function ref(s) {
  assert.equal(typeof s, "string");
  const [left, right, ...extra] = s.split(".");
  assert.equal(extra.length, 0);
  return (
    ident(left) +
    (right === undefined ? "" : "." + (right === "*" ? "*" : ident(right)))
  );
}
function expr(v) {
  if (v === null) return "NULL";
  if (Number.isSafeInteger(v) && v >= 0) return String(v);
  if (Array.isArray(v)) {
    const [op, left, right, upper] = v;
    assert(operators.includes(op));
    const between = op.endsWith("between");
    assert.equal(v.length, between ? 4 : 3);
    const rhs = op.endsWith("in")
      ? "(" + (Array.isArray(right) ? map(right, expr) : query(right)) + ")"
      : expr(right);
    return (
      expr(left) +
      " " +
      op.toUpperCase() +
      " " +
      rhs +
      (between ? " AND " + expr(upper) : "")
    );
  }
  if (Object.hasOwn(v, "literal")) {
    keys(v, "literal");
    assert(
      typeof v.literal === "string" &&
        v.literal.length <= 8192 &&
        !v.literal.includes("\0"),
    );
    return "'" + v.literal.replaceAll("'", "''") + "'";
  }
  if (v.ref) {
    keys(v, "ref");
    return ref(v.ref);
  }
  if (v.param) {
    keys(v, "param");
    assert(Number.isInteger(v.param) && v.param > 0 && v.param <= 128);
    return "?" + v.param;
  }
  if (v.all) {
    keys(v, "all");
    return "*";
  }
  if (v.fn) {
    keys(v, "fn args");
    assert(Array.isArray(v.args));
    return (
      allowed(v.fn, functions) +
      "(" +
      (v.args.length ? map(v.args, expr) : "") +
      ")"
    );
  }
  if (v.branches) {
    keys(v, "branches match otherwise");
    return (
      "CASE" +
      (Object.hasOwn(v, "match") ? " " + expr(v.match) : "") +
      " " +
      map(
        v.branches,
        (b) => {
          keys(b, "when then");
          return "WHEN " + expr(b.when) + " THEN " + expr(b.then);
        },
        " ",
      ) +
      clause(v, "otherwise", "ELSE", expr) +
      " END"
    );
  }
  if (v.cast) {
    keys(v, "cast value");
    return "CAST(" + expr(v.value) + " AS " + allowed(v.cast, "blob") + ")";
  }
  if (v.raise) {
    keys(v, "raise message");
    return (
      "RAISE(" +
      allowed(v.raise, "abort ignore") +
      (v.message ? "," + expr(v.message) : "") +
      ")"
    );
  }
  if (v.exists) {
    keys(v, "exists");
    return "EXISTS(" + query(v.exists) + ")";
  }
  if (Object.hasOwn(v, "group")) {
    keys(v, "group");
    return "(" + (v.group?.select ? query(v.group) : expr(v.group)) + ")";
  }
  if (v.negative) {
    keys(v, "negative");
    return "- " + expr(v.negative);
  }
  keys(v, "not");
  return "NOT " + expr(v.not);
}
function source(s) {
  const { as, alias: short, ...value } = s;
  if (value.rows) keys(value, "rows");
  else assert(value.ref || value.fn);
  return (value.rows ? "(" + query(value.rows) + ")" : expr(value)) + alias(s);
}
function query(q) {
  keys(q, "with select from joins where groupBy having orderBy limit");
  let text = q.with
    ? "WITH " +
      map(q.with, (c) => {
        keys(c, "name rows");
        return ident(c.name) + " AS (" + query(c.rows) + ")";
      }) +
      " "
    : "";
  text +=
    "SELECT " +
    map(q.select, (p) => {
      keys(p, "value as alias");
      return expr(p.value) + alias(p);
    });
  if (q.from) text += " FROM " + source(q.from);
  for (const j of q.joins ?? []) {
    keys(j, "kind source using on");
    assert(["inner", "left"].includes(j.kind));
    text +=
      (j.kind === "left" ? " LEFT JOIN " : " JOIN ") +
      source(j.source) +
      (j.using ? " USING" + cols(j.using) : clause(j, "on", "ON", expr));
  }
  return (
    text +
    clause(q, "where", "WHERE", expr) +
    clause(q, "groupBy", "GROUP BY", (a) => map(a, expr)) +
    clause(q, "having", "HAVING", expr) +
    clause(q, "orderBy", "ORDER BY", (a) => map(a, expr)) +
    clause(q, "limit", "LIMIT", expr)
  );
}
function assignments(q) {
  return (
    " SET " +
    map(q.set, (p) => {
      keys(p, "field value");
      return (
        (Array.isArray(p.field) ? cols(p.field) : ident(p.field)) +
        "=" +
        expr(p.value)
      );
    }) +
    clause(q, "where", "WHERE", expr)
  );
}
function operation(q) {
  if (q.select) return query(q);
  if (q.update) {
    keys(q, "update as alias set where");
    return "UPDATE " + ident(q.update) + alias(q) + assignments(q);
  }
  keys(q, "insert replace columns values rows conflict change");
  assert(!!q.values !== !!q.rows);
  let text =
    "INSERT" +
    (q.replace ? " OR REPLACE" : "") +
    " INTO " +
    ident(q.insert) +
    (q.columns ? cols(q.columns) : "");
  text += q.values
    ? " VALUES" + map(q.values, (r) => "(" + map(r, expr) + ")")
    : " " + query(q.rows);
  if (q.conflict) {
    assert(Array.isArray(q.conflict));
    if (q.change) keys(q.change, "set where");
    text +=
      " ON CONFLICT" +
      (q.conflict.length ? cols(q.conflict) : "") +
      " DO " +
      (q.change ? "UPDATE" + assignments(q.change) : "NOTHING");
  }
  return text;
}
function field(f) {
  if (f.name) {
    keys(f, "name type rules");
    return (
      ident(f.name) +
      " " +
      allowed(f.type, "integer text") +
      (f.rules ? " " + map(f.rules, field, " ") : "")
    );
  }
  if (f.primary) {
    keys(f, "primary sequence");
    return (
      "PRIMARY KEY" +
      (f.primary === true ? "" : cols(f.primary)) +
      (f.sequence ? " AUTOINCREMENT" : "")
    );
  }
  if (f.unique) {
    keys(f, "unique");
    return "UNIQUE" + (f.unique === true ? "" : cols(f.unique));
  }
  if (f.required) {
    keys(f, "required");
    return "NOT NULL";
  }
  if (Object.hasOwn(f, "default")) {
    keys(f, "default");
    return "DEFAULT " + expr(f.default);
  }
  if (f.check) {
    keys(f, "check");
    return "CHECK(" + expr(f.check) + ")";
  }
  keys(f, "foreign references fields cascade");
  return (
    (f.foreign ? "FOREIGN KEY" + cols(f.foreign) + " " : "") +
    "REFERENCES " +
    ident(f.references) +
    cols(f.fields) +
    (f.cascade ? " ON DELETE CASCADE" : "")
  );
}
function schema(q) {
  const prefix = q.ifMissing ? " IF NOT EXISTS " : " ";
  if (q.transaction) {
    keys(q, "transaction");
    return allowed(q.transaction, "begin commit");
  }
  if (q.version) {
    keys(q, "version");
    assert.equal(q.version, 1);
    return "PRAGMA user_version=1";
  }
  if (q.removeView) {
    keys(q, "removeView");
    return "DROP VIEW IF EXISTS " + ident(q.removeView);
  }
  if (q.table) {
    keys(q, "table ifMissing fields strict");
    return (
      "CREATE TABLE" +
      prefix +
      ident(q.table) +
      "(" +
      map(q.fields, field) +
      ")" +
      (q.strict ? " STRICT" : "")
    );
  }
  if (q.index) {
    keys(q, "index ifMissing unique on columns where");
    return (
      "CREATE " +
      (q.unique ? "UNIQUE " : "") +
      "INDEX" +
      prefix +
      ident(q.index) +
      " ON " +
      ident(q.on) +
      cols(q.columns) +
      clause(q, "where", "WHERE", expr)
    );
  }
  if (q.view) {
    keys(q, "view ifMissing columns rows");
    return (
      "CREATE VIEW" +
      prefix +
      ident(q.view) +
      (q.columns ? cols(q.columns) : "") +
      " AS " +
      query(q.rows)
    );
  }
  if (q.trigger) {
    keys(q, "trigger ifMissing timing event columns on when actions");
    return (
      "CREATE TRIGGER" +
      prefix +
      ident(q.trigger) +
      " " +
      allowed(q.timing, "before after instead") +
      (q.timing === "instead" ? " OF" : "") +
      " " +
      allowed(q.event, "insert update delete") +
      (q.columns ? " OF " + map(q.columns, ident) : "") +
      " ON " +
      ident(q.on) +
      clause(q, "when", "WHEN", expr) +
      " BEGIN\n" +
      map(q.actions, operation, ";\n") +
      ";\nEND"
    );
  }
  return operation(q);
}
function operationId(name, sql) {
  ident(name);
  return (
    "plan_" +
    createHash("sha256")
      .update(JSON.stringify([name, sql]))
      .digest("hex")
      .slice(0, 48)
  );
}

// Only the isolated authoring directory may be specialized. Both the incoming
// operation and the final staged bytes must match their provider grants.
function specialize(stage, definitions, route, index, name, transform) {
  const entries = Object.values(definitions.capabilities);
  const folder = join(stage, "statements");
  const prior = definitions.capabilities[route].config.statements[index].id;
  assert.match(prior, /^plan_[a-f0-9]{48}$/);
  const previous = join(folder, prior + ".sql");
  assert(lstatSync(previous).isFile());
  const source = readFileSync(previous, "utf8");
  assert.equal(operationId(name, source), prior);
  const text = transform(source);
  assert(typeof text === "string" && text.length > 0 && text !== source);
  const next = operationId(name, text);
  const path = join(folder, next + ".sql");
  const affected = entries.filter((cap) =>
    cap.config?.statements?.some((s) => s.id === prior),
  );
  for (const cap of affected) assert(cap.permissions.includes("sql:" + prior));
  writeFileSync(path, text, { flag: "wx", mode: 0o600 });
  assert.equal(operationId(name, readFileSync(path, "utf8")), next);
  for (const cap of entries) {
    for (const stmt of cap.config?.statements ?? [])
      if (stmt.id === prior) stmt.id = next;
    if (cap.permissions?.includes("sql:" + prior))
      cap.permissions = cap.permissions
        .map((p) => (p === "sql:" + prior ? "sql:" + next : p))
        .sort();
  }
  unlinkSync(previous);
  return next;
}

function compile(plan) {
  assert.equal(plan.version, 1);
  keys(plan, "version operations migrations");
  const operations = new Map(),
    migrations = new Map();
  for (const [name, definition] of Object.entries(plan.operations)) {
    ident(name);
    const sql = operation(definition) + "\n";
    const id = operationId(name, sql);
    operations.set(name, { id, sql });
  }
  for (const [name, steps] of Object.entries(plan.migrations)) {
    assert.match(name, /^[a-z][a-z0-9_-]{0,62}$/);
    migrations.set(name, map(steps, schema, ";\n") + ";\n");
  }
  return { operations, migrations };
}

const { fileURLToPath } = require("node:url");
const { resolve, dirname, basename } = require("node:path");
function directory(base) {
  return base instanceof URL ? fileURLToPath(base) : base;
}
function load(base) {
  const file = join(directory(base), "record-plan.json");
  assert(lstatSync(file).isFile(), "Invalid record plan");
  const data = readFileSync(file);
  assert(data.length <= 2 ** 20);
  return compile(JSON.parse(data));
}
function lookup(base, name) {
  const path = resolve(directory(base), name);
  const file = basename(path);
  const parent = dirname(path);
  if (basename(parent) === "statements") {
    const records = load(dirname(parent));
    const op =
      records.operations.get(file) ??
      [...records.operations.values()].find((op) => op.id === file);
    assert(op, "Unknown record operation " + name);
    return op.sql;
  }
  const sql = load(parent).migrations.get(file);
  assert(sql, "Unknown record migration " + name);
  return sql;
}
function stage(source, dest) {
  const { operations, migrations } = load(source);
  mkdirSync(join(dest, "statements"), { recursive: true, mode: 0o700 });
  function put(path, sql) {
    writeFileSync(join(dest, path), sql, { flag: "wx", mode: 0o600 });
  }
  for (const { id, sql } of operations.values())
    put("statements/" + id + ".sql", sql);
  if (migrations.has("schema")) put("schema.sql", migrations.get("schema"));
}
module.exports = { operationId, specialize, compile, load, lookup, stage };
if (require.main === module)
  process.stdout.write(lookup(process.argv[2], process.argv[3]));
