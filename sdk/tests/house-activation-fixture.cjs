// Publisher fixture only. The synthetic passages are checked against the PMD
// seed by checkPassages before the factory can publish the generated files.
const crypto = require("node:crypto");
const sorted = (x) =>
  Array.isArray(x)
    ? x.map(sorted)
    : x && typeof x === "object"
      ? Object.fromEntries(
          Object.keys(x)
            .sort()
            .map((k) => [k, sorted(x[k])]),
        )
      : x;
const pin = (value) =>
  crypto
    .createHash("sha256")
    .update(JSON.stringify(sorted(value)))
    .digest("hex");

module.exports = function enroll({
  deployment,
  profile,
  recipe,
  providers,
  access,
  workers,
  plan,
  steps,
  release,
  component,
  participants,
}) {
  const { controller, subject, services } = plan;
  const { identities, routes } = deployment;
  if (!participants.includes(controller))
    throw Error("Missing activation controller");
  const tenant = identities[controller].tenant;
  const jobs = [],
    roster = [],
    bindings = [];
  for (const { actor, firm, principal, analyst, route } of services) {
    const cap = workers.capabilities[route],
      model = cap.config.model_route;
    if (
      identities[actor] ||
      !participants.includes(principal) ||
      identities[principal].tenant !== tenant ||
      !access.actors[principal]?.includes("invoke:" + analyst) ||
      access.bindings[model]?.actor !== actor ||
      cap.config.max_tools !== 0 ||
      cap.config.instructions !==
        workers.capabilities[analyst].config.instructions
    )
      throw Error("Invalid analyst assignment");
    const starts = [];
    function collect(block, reader, document) {
      for (const [i, step] of block.entries()) {
        if (step.op === "branch") {
          collect(
            step.yes,
            step.field === "actor" ? step.equals : reader,
            step.field === "pmd_sha256" ? step.equals : document,
          );
          collect(step.no, reader, document);
        }
        if (step.op !== "call" || step.target !== analyst) continue;
        const prompt = block[i - 1];
        if (
          reader !== principal ||
          !/^[a-f0-9]{64}$/.test(document) ||
          prompt?.op !== "set" ||
          prompt.into !== step.input.prompt
        )
          throw Error("Unbound analyst input");
        starts.push({
          route,
          contract: workers.application_id + "." + route + "@1",
          key: "doc_" + pin([document, route, prompt.value]).slice(0, 60),
          evidence: { component, publication: document },
          input: { prompt: prompt.value },
        });
      }
    }
    collect(steps);
    if (
      !starts.length ||
      new Set(starts.map((s) => s.key)).size !== starts.length
    )
      throw Error("Missing or duplicate review");
    const job = {
      runner: actor,
      dedicated_timer_store: deployment.execution_store.route,
      executions: [],
      starts,
    };
    jobs.push(job);
    bindings.push({ actor, firm, policy: pin(job) });
    roster.push({
      actor,
      firm,
      capacity: 1,
      qualifications: [],
      roles: [],
      clearance: [subject],
    });
    identities[actor] = {
      tenant,
      actor,
      scopes: ["invoke:" + route, ...cap.permissions],
    };
  }
  const activation = {
    controller,
    subject,
    release,
    expires_ms: plan.expires_ms,
    workers: bindings,
  };
  const directory = { activation, workers: roster, evidence: [] };
  const instruction = pin([tenant, activation]);
  const grants = new Set(["fs:workforce"]);
  function grant(actor, scope) {
    if (identities[actor].tenant !== tenant)
      throw Error("Cross-tenant enrollment");
    identities[actor].scopes.push("fs:workforce", "invoke:workforce", scope);
    grants.add(scope);
  }
  grant(profile.actor, "workforce:initialize:" + pin(directory));
  for (const { actor } of services)
    grant(actor, "workforce:observe:" + instruction);
  for (const actor of participants)
    grant(
      actor,
      "workforce:" +
        (actor === controller ? "activate" : "watch") +
        ":" +
        instruction,
    );
  profile.workforce_directory = sorted(directory);
  profile.workforce_review = ["workforce", "local.workforce@1", "fs:workforce"];
  // Ports are private to the session. The authenticated factory binds the
  // enrolled source digest to the component built for those ports.
  profile.activated_components = { [component]: "{{component:" + component + "}}" };
  profile.continuations = { activated: jobs };
  recipe.requires_activated_continuations = true;
  recipe.directories.push("project/workforce");
  routes.workforce = {
    infrastructure: true,
    files: [
      {
        guest_path: "/data",
        path: "{{session}}/project/workforce",
        read_only: false,
        scope: "fs:workforce",
      },
    ],
  };
  providers.workforce = {
    capability: "workforce",
    contract: profile.workforce_review[1],
    max_grants: [...grants].sort(),
  };
};
