// Package only statements named by the final provider grants. Never infer
// permissions from a directory listing or from a capability's route name.
const fs = require("node:fs");
const path = require("node:path");

module.exports = function statements(root, grants) {
  const directories = ["portfolio", "signing", "signing/delivery", "clearance"];
  const generated = new Map();
  for (const dir of directories) {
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
    const matches = directories
      .map((dir) => path.join(root, dir, "statements", name))
      .filter((file) =>
        fs.lstatSync(file, { throwIfNoEntry: false })?.isFile(),
      );
    if (generated.has(name)) matches.push(generated.get(name));
    if (matches.length !== 1 || files.has(name))
      throw Error("Expected one source and one grant for " + name);
    files.set(name, matches[0]);
  }
  return files;
};
