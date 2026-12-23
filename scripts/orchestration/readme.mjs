// Check the public install recipe without executing commands from a document.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
const read = path => readFileSync(path, "utf8");
const version = read("Cargo.toml").match(/^version = "(\d+\.\d+\.\d+)"$/m)[1];
assert(read("scripts/binstall/preview.toml").includes('version = "' + version + '"'));
const readme = read("README.md");
const install = readme.split("## Install Fastgentic\n")[1].split("\n## ")[0];
const blocks = [...install.matchAll(/```sh\n([\s\S]*?)\n```/g)].map(m => m[1]);
const repo = "profitgrowinginnovator/fastgentic";
assert.deepEqual(blocks, [[
  'preview=$(mktemp -d)',
  'curl -fsSL https://raw.githubusercontent.com/' + repo + '/v' + version + '/scripts/binstall/preview.toml -o "$preview/Cargo.toml" &&',
  '  cargo binstall --only-signed --strategies crate-meta-data --bin fastgentic --manifest-path "$preview/Cargo.toml" fastgentic &&',
  '  fastgentic --version',
].join("\n")]);
assert(install.includes("`cargo binstall fastgentic`"), "Missing stable install");
const expected = JSON.parse(read("scripts/demos/catalog.json")).demos
  .filter(entry => entry.builder.script === "scripts/demos/webchat.mjs")
  .map(({manifest, id}) => {
    assert(JSON.parse(read(manifest)));
    return "fastgentic demo prepare github:" + repo + "@v" + version + ":" + manifest + "\nfastgentic demo run " + id;
  });
assert(expected.length > 0);
const actual = [...readme.matchAll(/```sh\n(fastgentic demo prepare [\s\S]*?)\n```/g)].map(m => m[1]);
assert.deepEqual(actual.sort(), expected.sort());
