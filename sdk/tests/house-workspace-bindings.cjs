// Offline generation only. Bind explicitly exposed exports to the selected
// application definitions. Never discover public endpoints from provider grants.
module.exports = function workspaceBindings(
  deployment,
  applications,
  browser,
  sample,
  access,
) {
  const apps = new Map(applications.map((app) => [app.application_id, app]));
  const identity = deployment.identities[browser.actor];
  if (
    !identity ||
    identity.actor !== browser.actor ||
    apps.size !== applications.length
  )
    throw Error("Invalid workspace identity or repeated application");
  function binding(name, exposed = false) {
    if (!/^[a-z][a-z0-9_]{0,63}\.[a-z][a-z0-9_]{0,63}$/.test(name))
      throw Error("Invalid workspace capability");
    const [application, capability] = name.split(".");
    const app = apps.get(application);
    const route = deployment.routes[capability];
    if (
      !app ||
      !Object.hasOwn(app.capabilities, capability) ||
      !route ||
      route.infrastructure !== false ||
      (exposed && !Object.hasOwn(app.exports, capability)) ||
      applications.some(
        (other) =>
          other !== app && Object.hasOwn(other.capabilities, capability),
      )
    )
      throw Error(
        "Missing, private or ambiguous application capability " + name,
      );
    return [capability, name + "@1"];
  }
  const aliases = {};
  for (const declaration of [browser, sample, access]) {
    if (!declaration) continue;
    for (const { name, require: scope } of declaration.expose) {
      if (Object.hasOwn(aliases, name))
        throw Error("Repeated public capability");
      const route = binding(name, true);
      if (scope !== undefined) {
        const match = /^invoke:([a-z][a-z0-9_]{0,63})$/.exec(scope);
        if (!match || !Object.hasOwn(deployment.routes, match[1]))
          throw Error("Unknown required scope");
        route.push(scope);
      }
      aliases[name] = route;
    }
  }
  const { documents } = browser;
  function upload(commands) {
    return {
      authorize: binding(commands.authorize),
      record: binding(commands.record),
    };
  }
  return {
    actor: browser.actor,
    workspace_deployment: "deployment.json",
    public: aliases,
    artifact_read: {
      directory: documents.directory,
      route: binding(documents.read),
    },
    artifact_upload: {
      directory: documents.incoming,
      validator: "{{assets}}/bin/pmd",
      validator_sha256: documents.validator_sha256,
      revision: { mirrors: documents.mirrors, ...upload(documents.revision) },
      ...(sample ? upload(sample.upload) : {}),
    },
  };
};
