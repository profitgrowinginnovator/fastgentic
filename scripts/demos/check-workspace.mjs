// Fast, read-only PR preflight. The signed browser journey still runs on main.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const read = (path) => JSON.parse(readFileSync(path, "utf8"));
const id = process.argv[2];
assert.match(id, /^[a-z][a-z0-9-]{0,63}$/);
const entries = read("scripts/demos/catalog.json").demos.filter(
  (d) => d.id === id,
);
assert.equal(entries.length, 1);
const [entry] = entries;
assert.equal(entry.verify_restart, true);
assert.equal(entry.verify_handoff, true);
assert.equal(entry.builder.script, "scripts/demos/webchat.mjs");

function input(path) {
  assert.ok(
    entry.delivery_inputs.includes(path),
    "Untracked workspace input " + path,
  );
  assert.ok(path.startsWith("examples/" + id + "/") && !path.includes(".."));
  return read(path);
}

const manifest = input(entry.manifest);
assert.equal(manifest.id, id);
assert.deepEqual(manifest.platforms, ["portable"]);
assert.ok(manifest.services.length);
for (const service of manifest.services) {
  assert.equal(service.kind, "installed");
  assert.equal(service.artifact, "fastgentic");
}
const site = input("examples/" + id + "/webchat.json");
const workspace = input(site.workspace);
const { deployment, profile } = input(site.bindings);
const scenario = read("scripts/demos/webchat-browser.json")[id];
const actors = new Set(site.participants);
assert.equal(actors.size, site.participants.length);
assert.ok(!actors.has(profile.actor));
assert.equal(
  Boolean(profile.record_migrations?.length),
  Boolean(manifest.requires?.includes("record-migrations")),
);
const reviewer = scenario.reviewer?.actor;
assert.deepEqual(
  [...actors].sort(),
  [...scenario.participants, ...(reviewer ? [reviewer] : [])].sort(),
);
for (const actor of actors) {
  const identity = deployment.identities[actor];
  assert.equal(identity.actor, actor);
  assert.equal(identity.tenant, deployment.identities[profile.actor].tenant);
}
const apps = new Map(
  Object.entries(site.applications).map(([name, path]) => [name, input(path)]),
);
const tasks = workspace.detail.tasks;
assert.equal(tasks.length, scenario.tasks.length);
for (const [index, task] of tasks.entries()) {
  const app = apps.get(task.application);
  const route = task.capability;
  const expected = scenario.tasks[index];
  assert.equal(task.label, expected.row);
  assert.ok(Object.hasOwn(app.exports, route));
  assert.equal(profile.public[task.application + "." + route][0], route);
  assert.ok(profile.assignment_keys[route]);
  const actions = Object.entries(app.actions).filter(
    ([, action]) => action.capability === route,
  );
  const events = actions.map(([, action]) => action.execution_event);
  assert.deepEqual(
    events
      .filter((e) => !e.actor)
      .map((e) => e.label)
      .sort(),
    [...expected.actions].sort(),
  );
  for (const [name, action] of actions) {
    const event = action.execution_event;
    const step = app.capabilities[route].config.steps.find(
      (s) => s.op === "human_choice" && s.subscription === event.subscription,
    );
    assert.ok(
      step?.choices.includes(event.payload.choice),
      "Unbound decision " + name,
    );
    const delegated = Boolean(event.actor);
    assert.equal(step.assignee, event.actor ?? "$actor");
    if (delegated) {
      assert.equal(step.independent, true);
      assert.equal(event.actor, reviewer);
      assert.equal(workspace.assignedInbox.actor, reviewer);
      assert.equal(task.waitingSubscription, event.subscription);
    }
    for (const actor of actors) {
      const scopes = deployment.identities[actor].scopes;
      assert.equal(
        scopes.includes("deliver:" + event.subscription),
        delegated ? actor === reviewer : actor !== reviewer,
      );
      assert.equal(scopes.includes("invoke:" + route), actor !== reviewer);
    }
  }
}
console.log(
  id,
  "checked",
  tasks.length,
  "task bindings and",
  actors.size,
  "independent identities",
);
