// Synthetic H19 package only. The publisher signs the resulting public recipe
// during the retained-session test. Never modify the installed v1 package.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync, copyFileSync } from "node:fs";
import { join, relative } from "node:path";
import assert from "node:assert/strict";

const source = "examples/house-buying";
const dir = process.argv[2];
const read = (file) => JSON.parse(readFileSync(file, "utf8"));
const save = (file, value) => writeFileSync(file, JSON.stringify(value));
mkdirSync(dir);
for (const file of ["demo.json", "launch.json"])
  copyFileSync(join(source, file), join(dir, file));
const config = read(join(source, "webchat.json"));
const app = read(config.applications.portfolio);
assert.equal(app.version, "0.9.0");
app.version = "0.10.0";
const flow = app.capabilities.price_review.config;
const decision = flow.steps.findIndex(
  (step) => step.subscription === "price_decision",
);
assert.ok(decision > 0);
flow.fields.checked = "text";
flow.steps.splice(decision, 0, {
  ...flow.steps[decision],
  subscription: "price_check",
  choices: ["confirm_details"],
  into: "checked",
});
const elements = app.ui.price_review.spec.elements;
elements.receipt.props.rows.push({
  label: "Before deciding",
  value: "Check the revised price and property details",
});
if (process.env.FASTGENTIC_TEST_SCHEMA_UPGRADE === "1")
  elements.receipt.props.rows.push({
    label: "Document checklist",
    value: "Confirm the lender letter and fixtures schedule match this offer",
  });
elements.review.children.splice(1, 0, "confirm_details");
elements.confirm_details = structuredClone(elements.accept_price);
elements.confirm_details.props.actionId = "confirm_details";
elements.confirm_details.on.press.action = "confirm_details";
app.actions.confirm_details = {
  capability: "price_review",
  execution_event: {
    label: "Confirm price details",
    subscription: "price_check",
    payload: { choice: "confirm_details" },
  },
};
config.applications.portfolio = relative(
  process.cwd(),
  join(dir, "application.json"),
);
save(config.applications.portfolio, app);
save(join(dir, "webchat.json"), config);
const out = join(dir, "app");
execFileSync(
  process.execPath,
  [
    "scripts/demos/webchat.mjs",
    join(dir, "build"),
    out,
    process.env.FASTGENTIC_RETAINED_RUNTIME,
    join(dir, "demo.json"),
  ],
  { stdio: "inherit" },
);
const path = join(out, "templates/project/deployment.json");
const deployment = read(path);
for (const actor of ["buyer", "seller"]) {
  const scopes = deployment.identities[actor].scopes;
  assert.ok(scopes.includes("deliver:price_decision"));
  scopes.push("deliver:price_check");
}
save(path, deployment);
