// Package only statements named by the final provider grants. Never infer
// permissions from a directory listing or from a capability's route name.
const fs = require("node:fs");
const path = require("node:path");

module.exports = function statements(root, grants) {
  const directories = ["portfolio", "signing", "signing/delivery", "clearance"];
  const files = new Map();
  for (const grant of grants) {
    if (grant === "fs:sql") continue;
    if (!/^sql:[a-z][a-z0-9_]*$/.test(grant))
      throw Error("Invalid statement grant");
    const name = grant.slice(4) + ".sql";
    const matches = directories
      .map((dir) => path.join(root, dir, "statements", name))
      .filter((file) => fs.lstatSync(file, { throwIfNoEntry: false })?.isFile());
    if (matches.length !== 1 || files.has(name))
      throw Error("Expected one source and one grant for " + name);
    files.set(name, matches[0]);
  }
  return files;
};
