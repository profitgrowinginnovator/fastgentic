// Package only statements named by the final provider grants. Never infer
// permissions from a directory listing or from a capability's route name.
const fs = require("node:fs");
const path = require("node:path");

module.exports = function statements(root, grants) {
  const directories = ["portfolio", "signing", "signing/delivery", "clearance"];
  const generated = new Map();
  for (const dir of directories) {
    const plan = path.join(root, dir, "record-plan.json");
    if (fs.lstatSync(plan, { throwIfNoEntry: false })) {
      for (const { id, sql } of require("./house-record-plan.cjs")
        .load(path.dirname(plan))
        .operations.values()) {
        if (generated.has(id + ".sql")) throw Error("Duplicate record plan");
        generated.set(id + ".sql", Buffer.from(sql));
      }
    }
    const file = path.join(root, dir, "guard.json");
    if (!fs.lstatSync(file, { throwIfNoEntry: false })?.isFile()) continue;
    for (const { name, text } of require("./house-guard.cjs")(
      JSON.parse(fs.readFileSync(file, "utf8")),
    )) {
      if (generated.has(name + ".sql")) throw Error("Duplicate guard");
      generated.set(name + ".sql", Buffer.from(text));
    }
  }
  const files = new Map();
  for (const grant of grants) {
    if (grant === "fs:sql") continue;
    if (!/^sql:[a-z][a-z0-9_]*$/.test(grant))
      throw Error("Invalid statement grant");
    const name = grant.slice(4) + ".sql";
    if (!generated.has(name) || files.has(name))
      throw Error("Expected one source and one grant for " + name);
    files.set(name, generated.get(name));
  }
  return files;
};
