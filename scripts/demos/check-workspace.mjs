import { createHash } from "node:crypto";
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

  const descriptor = input(entry.manifest);
  assert.equal(descriptor.schema_version, 2);
  assert.equal(descriptor.id, id);
  assert.equal(descriptor.application.source, "./application.wasm");
  assert.equal(descriptor.application.sha256, "publication");
  const manifest = input("examples/" + id + "/launch.json");
  assert.equal(descriptor.version, manifest.version);
  assert.equal(descriptor.launch_sha256, createHash("sha256").update(JSON.stringify(manifest)).digest("hex"));
  assert.equal(manifest.id, id);
  assert.deepEqual(manifest.platforms, ["portable"]);
  assert.ok(manifest.services.length);
  const started = new Set();
  for (const service of manifest.services) {
    assert(!started.has(service.id), "Duplicate service");
    assert(service.depends_on.every(name => started.has(name)), "Invalid service dependency order");
    started.add(service.id);
    assert.equal(service.kind, "installed");
    assert.equal(service.artifact, "fastgentic");
  }
  const site = input("examples/" + id + "/webchat.json");
  assert.ok(Object.hasOwn(site.applications, site.root));
  const workspace = input(site.workspace);
  const { deployment, profile } = input(site.bindings);
  assert.equal(site.deployment.schema_version, 2);
  assert.equal(site.deployment.scope.application, id);
  assert.equal(site.deployment.scope.tenant, deployment.identities[profile.actor].tenant);
  assert.ok(!Object.hasOwn(profile, "record_migrations"), "Duplicate migration declaration");
  const scenario = read("scripts/demos/webchat-browser.json")[id];
  const actors = new Set(site.participants);
  assert.equal(actors.size, site.participants.length);
  assert.ok(!actors.has(profile.actor));
  if (scenario.records)
    assert.ok(site.deployment.record_migrations?.length, "Missing startup migrations");
  assert.equal(
    Boolean(site.deployment.record_migrations?.length),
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
  const listener = manifest.services.find((service) => service.id === "peer");
  assert.equal(Boolean(listener), Boolean(site.mcpPeer));
  if (listener) {
    const { application, tools, route } = site.mcpPeer;
    assert.notEqual(application, site.root);
    assert(!Object.hasOwn(deployment.routes, route));
    assert(listener.depends_on.includes("factory"));
    assert(manifest.services.find((s) => s.frontend).depends_on.includes(listener.id));
    const peer = apps.get(application);
    const names = new Set();
    for (const tool of input(tools).bindings.mcp.tools) {
      assert(!names.has(tool.name));
      names.add(tool.name);
      assert(Object.hasOwn(peer.exports, tool.name));
      assert.equal(tool.contract, peer.application_id + "." + tool.name + "@1");
      assert.deepEqual(peer.capabilities[tool.name].permissions, []);
      assert(!Object.hasOwn(deployment.routes, tool.name));
    }
    // A signed helper still needs an installed route when another capability invokes it.
    for (const [id, app] of apps) {
      if (id === application) continue;
      for (const capability of Object.values(app.capabilities)) {
        for (const grant of capability.permissions) {
          if (!grant.startsWith("invoke:")) continue;
          const target = grant.slice(7);
          if (!Object.hasOwn(app.capabilities, target)) continue;
          const binding = deployment.routes[target];
          assert.ok(binding, "Missing internal route " + target);
          assert.equal(binding.component, "{{session}}/project/" + id + ".wasm");
          assert.equal(binding.release, "{{session}}/project/" + target + ".signed.json");
        }
      }
    }
    const consumers = [...apps.values()].flatMap(app =>
      Object.values(app.capabilities).filter(cap => cap.permissions.includes("invoke:" + route)));
    assert(consumers.length);
    for (const cap of consumers) {
      assert(cap.permissions.includes("fs:mcp-client"));
      const grants = cap.permissions.filter(p => p.startsWith("mcp:tool:"));
      assert(grants.length && grants.every(g => names.has(g.slice(9))));
      assert(!cap.permissions.some(p => p.startsWith("tcp:connect:")));
    }
  }
  if (scenario.records) {
    const { namespace, entity } = scenario.records;
    const plans = new Map();
    for (const migration of site.deployment.record_migrations) {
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
        if (workspace.assignedInbox.discovery) {
          assert.deepEqual(workspace.assignedInbox.discovery, { route, subscription: event.subscription });
          delegatedScopes.add("discover:" + route + ":" + event.subscription);
        }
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
