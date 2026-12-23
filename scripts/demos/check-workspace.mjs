// Fast, read-only PR preflight. The signed browser journey still runs on main.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const readJSON = (path) => JSON.parse(readFileSync(path, "utf8"));
export function checkWorkspace(id, read = readJSON) {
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
  if (scenario.records)
    assert.ok(profile.record_migrations?.length, "Missing startup migrations");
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
    Object.entries(site.applications).map(([name, path]) => [
      name,
      input(path),
    ]),
  );
  if (scenario.records) {
    const { namespace, entity } = scenario.records;
    const plans = new Map();
    for (const migration of profile.record_migrations) {
      assert.ok(
        !plans.has(migration.namespace),
        "Duplicate migration namespace",
      );
      assert.deepEqual(migration.operation, { op: "migrate", dry_run: false });
      plans.set(migration.namespace, migration.history);
    }
    assert.ok(plans.has(namespace), "Missing observed namespace");
    assert.ok(Object.hasOwn(plans.get(namespace).at(-1).entities, entity));
    const writes = [...apps.values()].flatMap((app) =>
      Object.values(app.capabilities).filter(
        (cap) =>
          cap.kind === "fastgentic.sor@1" &&
          cap.config.operation.op === "transaction",
      ),
    );
    for (const { config } of writes) {
      assert.ok(
        plans.has(config.namespace),
        "Record write has no startup migration",
      );
      assert.deepEqual(
        config.history,
        plans.get(config.namespace),
        "Record schema differs from startup migration",
      );
    }
    assert.ok(
      writes.some(
        ({ config }) =>
          config.namespace === namespace &&
          config.operation.changes.some((change) => change.entity === entity),
      ),
      "No record writes for observed entity",
    );
  }
  const tasks = workspace.detail.tasks;
  const delegatedLabels = [];
  const delegatedScopes = new Set();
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
        delegatedLabels.push(event.label);
        delegatedScopes.add("deliver:" + event.subscription);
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
  const decisions = Object.values(scenario.reviewer?.decisions ?? {});
  assert.deepEqual(
    delegatedLabels.sort(),
    [...new Set(decisions.map(([, label]) => label))].sort(),
    "Unexpected reviewer decisions",
  );
  if (reviewer) {
    assert.ok(decisions.length);
    assert.deepEqual(
      [...deployment.identities[reviewer].scopes].sort(),
      [...delegatedScopes].sort(),
      "Unexpected reviewer scopes",
    );
  }
  return { tasks: tasks.length, actors: actors.size };
}
if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(process.argv[1]).href
) {
  const id = process.argv[2];
  const { tasks, actors } = checkWorkspace(id);
  console.log(
    id,
    "checked",
    tasks,
    "task bindings and",
    actors,
    "independent identities",
  );
}
