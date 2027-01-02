// Offline authoring only. No JS engine or compiler is shipped to the operator.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import plans from "../../sdk/tests/house-record-plan.cjs";
import { installAttestations } from "../../sdk/tests/record-attestations.mjs";

const [source, dest] = process.argv.slice(2);
const read = (name) => JSON.parse(readFileSync(join(source, name), "utf8"));
const { capabilities } = read("application.json");
const statements = join(dest, "statements");
plans.stage(source, dest);
if (readdirSync(source).includes("attestations.json")) {
  installAttestations(statements, capabilities, read("attestations.json"));
}
const declared = new Set(
  Object.values(capabilities)
    .flatMap((c) => c.permissions ?? [])
    .filter((p) => p.startsWith("sql:")),
);
const generated = new Set(
  readdirSync(statements).map((name) => {
    assert.match(name, /^(plan|attest)_[a-f0-9]+\.sql$/);
    return "sql:" + name.slice(0, -4);
  }),
);
assert.deepEqual(
  generated,
  declared,
  "Generated operations differ from application grants",
);
