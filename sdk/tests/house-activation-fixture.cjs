// Publisher fixture only. The synthetic passages are checked against the PMD
// seed by checkSources before the factory can publish the generated files.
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

// Keep the original finding key. Only the authorised runtime materialises
// the complete worker input, after it has verified the actual source file.
function passageInput(prompt, publication, bytes, submitted) {
  const prefix =
    prompt
      .split("\n")
      .slice(0, submitted ? 1 : 2)
      .join("\n") + "\n";
  const body = Buffer.from(prompt.slice(prefix.length));
  const offset = bytes.indexOf(body);
  const sha = (data) => crypto.createHash("sha256").update(data).digest("hex");
  if (
    sha(bytes) !== publication ||
    !body.length ||
    offset < 0 ||
    offset !== bytes.lastIndexOf(body) ||
    Buffer.byteLength(JSON.stringify({ prompt })) > 12000
  )
    throw Error("Invalid or ambiguous evidence passage");
  return {
    input: { prompt: prefix },
    passage: {
      field: "prompt",
      offset,
      length: body.length,
      sha256: sha(body),
    },
  };
}

module.exports = function enroll({
  publicationBytes,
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
  receiptComponent,
  readerApplication,
}) {
  const { controller, subject, services } = plan;
  const { identities, routes } = deployment;
  if (!participants.includes(controller))
    throw Error("Missing activation controller");
  const tenant = identities[controller].tenant;
  const jobs = [],
    roster = [],
    bindings = [];
  for (const {
    actor,
    firm,
    principal,
    documents,
    route,
    submission,
  } of services) {
    const cap = workers.capabilities[route],
      model = cap.config.model_route;
    if (
      identities[actor] ||
      !participants.includes(principal) ||
      identities[principal].tenant !== tenant ||
      !access.actors[principal]?.every((s) => s.startsWith("deliver:")) ||
      access.bindings[model]?.actor !== actor ||
      cap.config.max_tools !== 0 ||
      cap.kind !== "fastgentic.worker@1"
    )
      throw Error("Invalid analyst assignment");
    const requests = [...documents];
    if (submission) {
      const identity = actor + "_receipt";
      if (identities[identity] || !receiptComponent)
        throw Error("Invalid receipt reader");
      const reader = plan.receipt_reader;
      const definition = readerApplication.capabilities[reader];
      const operations = definition?.config?.statements;
      const permission = "sql:" + operations?.[0]?.id;
      if (
        !/^[a-z][a-z0-9_]*$/.test(reader) ||
        definition?.kind !== "fastgentic.sor@1" ||
        operations?.length !== 1 ||
        operations[0].mode !== "read" ||
        !/^sql:plan_[a-f0-9]{48}$/.test(permission) ||
        definition.permissions.length !== 3 ||
        !["invoke:sql", "fs:sql", permission].every((p) =>
          definition.permissions.includes(p),
        )
      )
        throw Error("Invalid signed receipt reader");
      identities[identity] = {
        tenant,
        actor: identity,
        scopes: ["fs:sql", "invoke:sql", "invoke:" + reader, permission],
      };
      routes[reader] = { files: [], infrastructure: false };
      if (!providers.sql.max_grants.includes(permission))
        providers.sql.max_grants.push(permission);
      const { case_id, submitter, request, publication, prompt, document } =
        submission;
      requests.push({
        publication,
        prompt,
        document,
        gate: {
          identity,
          component: receiptComponent,
          route: reader,
          contract: readerApplication.application_id + "." + reader + "@1",
          permission,
          input: {
            case_id,
            submitter,
            request_id: request,
            pmd_sha256: publication,
          },
        },
      });
    }
    const starts = requests.map(
      ({ publication, prompt, document: parent, gate }) => {
        const key = "doc_" + pin([publication, route, prompt]).slice(0, 60);
        const { input, passage } = passageInput(
          prompt,
          publication,
          publicationBytes(publication),
          !!gate,
        );
        let matches = 0;
        function visit(block, reader, document) {
          for (const step of block) {
            if (step.op === "branch") {
              visit(
                step.yes,
                step.field === "actor" ? step.equals : reader,
                step.field === "pmd_sha256" ? step.equals : document,
              );
              visit(step.no, reader, document);
            }
            if (
              step.request?.work === "read_finding" &&
              step.request.key === key
            ) {
              if (
                step.request.worker !== actor ||
                reader !== principal ||
                document !== (parent ?? publication)
              )
                throw Error("Unbound finding");
              matches++;
            }
          }
        }
        visit(steps);
        if (matches !== 1)
          throw Error("Missing or ambiguous signed finding reader");
        return {
          route,
          contract: workers.application_id + "." + route + "@1",
          key,
          evidence: {
            component,
            publication,
            reader: principal,
            passage,
            ...(gate ? { submission: gate } : {}),
          },
          input,
        };
      },
    );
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
    identities[actor].scopes = [
      ...new Set([
        ...identities[actor].scopes,
        "fs:workforce",
        "invoke:workforce",
        scope,
      ]),
    ];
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
  for (const job of jobs)
    for (const {
      key,
      evidence: { reader },
    } of job.starts) {
      const binding = pin([tenant, job.runner, reader, key]);
      grant(job.runner, "workforce:publish:" + binding);
      grant(reader, "workforce:read:" + binding);
    }
  profile.workforce_directory = sorted(directory);
  profile.workforce_review = ["workforce", "local.workforce@1", "fs:workforce"];
  // Ports are private to the session. The authenticated factory binds the
  // enrolled source digest to the component built for those ports.
  profile.activated_components = {
    [component]: "{{component:" + component + "}}",
    ...(receiptComponent
      ? { [receiptComponent]: "{{component:" + receiptComponent + "}}" }
      : {}),
  };
  profile.continuations = { activated: jobs };
  recipe.requires_activated_continuations = true;
  recipe.requires_evidence_passages = true;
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

module.exports.checkSources = function (plan, sales, documents) {
  const matches = sales.filter((s) => s.address === plan.subject);
  if (matches.length !== 1 || !matches[0].assigned.includes(plan.controller))
    throw Error("Invalid property enrollment");
  const sale = matches[0];
  for (const service of plan.services)
    for (const { publication, prompt } of service.documents) {
      const doc = documents.get(publication);
      if (
        !doc?.review ||
        doc.case_id !== sale.id ||
        !doc.roles.includes(service.principal) ||
        !sale.assigned.includes(service.principal) ||
        typeof prompt !== "string" ||
        prompt.indexOf("\n") < 1 ||
        prompt.slice(prompt.indexOf("\n") + 1) !==
          "Passage from " +
            doc.title +
            ", revision " +
            doc.rev +
            ":\n" +
            doc.body
      )
        throw Error("Unverified analyst evidence");
    }
};

// Resolve questions only against the latest assigned revision. The PMD
// compilation step independently checks the publication digest and body.
module.exports.resolveRequests = function (policy, sample) {
  const plan = structuredClone(policy);
  const sales = sample.sales.filter((s) => s.address === plan.subject);
  if (sales.length !== 1) throw Error("Ambiguous property");
  const sale = sales[0];
  for (const service of plan.services) {
    if (service.submission) {
      const spec = service.submission;
      const found = sample.requests.filter(
        (r) => r.actor === spec.submitter && r.id === spec.request,
      );
      if (
        found.length !== 1 ||
        !sale.assigned.includes(spec.submitter) ||
        found[0].reader !== service.principal ||
        Object.keys(spec).length !== 5 ||
        !service.documents.some((d) => d.publication === spec.document) ||
        typeof spec.question !== "string" ||
        !spec.question.trim() ||
        /[\r\n]/.test(spec.question) ||
        !/^[0-9a-f]{64}$/.test(spec.publication)
      )
        throw Error("Invalid assigned submission");
      service.submission = {
        ...spec,
        case_id: sale.id,
        prompt: spec.question + "\n" + found[0].markdown,
      };
    }
    service.documents = service.documents.map((request) => {
      const { document, revision, question, publication } = request;
      const history = sample.documents.filter(
        (d) => d.case_id === sale.id && d.id === document,
      );
      const matches = history.filter((d) => d.rev === revision);
      if (
        Object.keys(request).length !== 4 ||
        !Number.isSafeInteger(revision) ||
        revision < 1 ||
        matches.length !== 1 ||
        history.some((d) => !Number.isSafeInteger(d.rev) || d.rev > revision) ||
        typeof question !== "string" ||
        !question.trim() ||
        /[\r\n]/.test(question) ||
        !matches[0].review ||
        !matches[0].roles.includes(service.principal) ||
        !sale.assigned.includes(service.principal)
      )
        throw Error("Invalid analyst request");
      const doc = matches[0];
      const prompt =
        question +
        "\nPassage from " +
        doc.title +
        ", revision " +
        revision +
        ":\n" +
        doc.body;
      return { publication, prompt };
    });
  }
  return plan;
};

module.exports.passageInput = passageInput;

// Disposable enrollment tests must use the same canonical policy digest.
module.exports.pin = pin;
