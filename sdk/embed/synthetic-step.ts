import type { FastgenticClient, Execution } from "@fastgentic/client";
import { workspaceRead } from "./workspace-read";

type Route = { application: string; capability: string };
type Fields = Record<string, string | number | boolean>;
type Choice = {
  label: string;
  action: string | null;
  receipt?: string;
  hold?: string;
  next?: string;
};
export type Step = {
  id?: string;
  stage?: number;
  updates?: Record<string, string>;
  decision?: {
    title: string;
    text: string;
    evidence?: string;
    choices: Choice[];
  };
  actor: string;
  title: string;
  upload?: { request: string; file: string; digest: string };
  findings?: Route & {
    input?: Fields;
    expected: Record<string, string>;
    reviews?: Record<string, Route & { input: Fields }>;
  };
  route?: Route;
  input?: Fields;
  task?: string;
  expected?: Fields;
  summary?: string;
  label?: string;
  revision?: number;
  file?: string;
  subject?: Record<string, string>;
};
export type Simulation = {
  interactive?: {
    labels: Record<
      "start" | "progress" | "held" | "controller" | "participant",
      string
    >;
    people: Record<string, string>;
    agents: Record<string, string>;
    milestones: string[];
    updates: string[][];
    prompts: Step[];
    order: string[];
  };
  controller: string;
  notice: string;
  subject: string;
  caseId: string;
  firms: Record<string, string>;
  steps: Step[];
  files: Record<string, string>;
};
export type Directory = Route & {
  input: string;
  tasks?: Array<Route & { inputOutput: string; source?: Route }>;
};
function check(ok: unknown): asserts ok {
  if (!ok) throw Error("Unverified simulation instruction");
}
// Resolve only declared steps. Every client action in the interactive route
// requires a local decision, including any future upload added to the plan.
export function interactiveSteps(plan: Simulation) {
  const ui = plan.interactive;
  check(ui && ui.order.length > 0 && ui.order.length <= 64);
  const all = [...plan.steps, ...ui.prompts];
  const ids = new Map(all.map((step) => [step.id, step]));
  check(ids.size === all.length && new Set(ui.order).size === ui.order.length);
  return ui.order.map((id, index) => {
    const step = ids.get(id);
    check(step && !!ui.people[step.actor] !== !!ui.agents[step.actor]);
    if (ui.people[step.actor]) check(step.decision?.choices.length);
    for (const c of step.decision?.choices ?? []) {
      check(
        (c.action || c.hold) && (!c.next || ui.order.indexOf(c.next) > index),
      );
    }
    return step;
  });
}
function same(a: Fields, b: Fields) {
  return (
    Object.keys(a).length === Object.keys(b).length &&
    Object.entries(b).every(([k, v]) => a[k] === v)
  );
}
async function verify(file: Blob, expected: string) {
  const bytes = new Uint8Array(
    await crypto.subtle.digest("SHA-256", await file.arrayBuffer()),
  );
  check(
    Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("") ===
      expected,
  );
  return file;
}
export async function command(
  client: FastgenticClient,
  plan: Simulation,
  signal: AbortSignal,
  label?: string,
) {
  const screen = await client.workScreen(
    ["@authorized"],
    { history: false, task: null, page: 0 },
    undefined,
    signal,
  );
  const card = (
    screen.spec as {
      elements: Record<string, { props: { title?: string; label?: string } }>;
    }
  ).elements;
  check(card.card.props.title === plan.subject);
  if (!label) {
    check(card.status.props.label === "Automation enabled");
    return;
  }
  const action = screen.actions.find((a) => a.label === label);
  check(action && screen.actions.length === 1);
  return client.workScreen(
    ["@authorized"],
    screen.page,
    { reference: action.reference },
    signal,
  );
}

export async function runStep(
  client: FastgenticClient,
  actor: string,
  plan: Simulation,
  index: number,
  detail: Directory,
  signal: AbortSignal,
) {
  const step = plan.steps[index],
    key = { [detail.input]: plan.caseId };
  check(step.actor === actor && (await client.identity(signal)) === actor);
  const active = () => command(client, plan, signal);
  await active();
  const read = async ({ application, capability }: Route, input: Fields) => {
    const result = await settle(
      await workspaceRead(client, { application, capability, input }, signal),
    );
    check(result.status === "completed" && result.output_json);
    return JSON.parse(result.output_json);
  };
  const file = (name: string, digest: string) =>
    verify(
      new Blob([
        Uint8Array.from(atob(plan.files[name]), (c) => c.charCodeAt(0)),
      ]),
      digest,
    );
  const wait = () => new Promise<void>((resolve) => setTimeout(resolve, 2000));
  if (step.findings) {
    const { expected } = step.findings;
    const required = Object.entries(expected);
    check(
      required.length > 0 &&
        required.every(([, v]) => typeof v === "string" && v.trim()),
    );
    for (let n = 0; n < 120; n++) {
      signal.throwIfAborted();
      const values = await read(step.findings, step.findings.input ?? {});
      signal.throwIfAborted();
      check(
        values &&
          typeof values === "object" &&
          !Array.isArray(values) &&
          Object.keys(values).length === required.length,
      );
      let pending = false;
      let conflict: string | undefined;
      for (const [field, expectedValue] of required) {
        check(Object.hasOwn(values, field));
        const value = values[field];
        check(typeof value === "string");
        if (value === "") pending = true;
        else if (![expectedValue, expectedValue + "\n"].includes(value))
          conflict ??= field;
      }
      if (conflict) {
        // Open only the assigned review. No action reference is consumed.
        const reviews = step.findings.reviews;
        check(reviews && Object.hasOwn(reviews, conflict));
        const { application, capability, input } = reviews[conflict];
        check(
          application === step.findings.application &&
            input[detail.input] === plan.caseId,
        );
        await active();
        signal.throwIfAborted();
        const bytes = new TextEncoder().encode(
          JSON.stringify([actor, application, capability, input]),
        );
        const digest = new Uint8Array(
          await crypto.subtle.digest("SHA-256", bytes),
        );
        const idempotencyKey =
          "review-" +
          Array.from(digest, (b) => b.toString(16).padStart(2, "0")).join("");
        const review = await settle(
          await workspaceRead(
            client,
            { application, capability, input, idempotencyKey },
            signal,
          ),
        );
        check(review.status === "waiting");
        throw Error("Assigned review pending");
      }
      if (!pending) return;
      await wait();
    }
    throw Error("Findings unavailable");
  }
  if (step.upload) {
    const { request, file: name, digest } = step.upload;
    const receipt = await client.submitArtifact(
      { caseId: plan.caseId, requestId: request },
      await file(name, digest),
      signal,
    );
    check(receipt.digest === digest);
    return;
  }
  let route = step.route,
    input = step.input;
  if (step.task) {
    const binding = detail.tasks?.find((t) => t.inputOutput === step.task);
    check(binding);
    route = binding;
    let fields = await read(binding.source ?? detail, key);
    // Remote receipts can arrive after the signing execution completes.
    for (let n = 0; n < 20 && !fields[step.task]; n++) {
      await wait();
      fields = await read(binding.source ?? detail, key);
    }
    check(
      fields[step.task] && (!step.summary || fields.summary === step.summary),
    );
    const payload = JSON.parse(fields[step.task]);
    input = payload;
    if (step.subject) {
      const s = step.subject;
      check(
        s.resource === plan.caseId &&
          same(payload, { ...key, task: s.task, subject: payload.subject }) &&
          same(JSON.parse(payload.subject), s),
      );
      const revision = async (part: "original" | "reviewed") =>
        verify(
          await client.readArtifact(
            { case_id: s.resource, request_id: s.task, revision_part: part },
            s.format === "docx"
              ? "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
              : "text/plain",
            signal,
          ),
          s[part],
        );
      await revision("original");
      if (step.file) {
        await active();
        await client.submitArtifact(
          { caseId: s.resource, requestId: s.task, assignedRevision: true },
          await file(step.file, s.reviewed),
          signal,
        );
      }
      await revision("reviewed");
    } else if (step.expected) check(same(payload, step.expected));
    else
      check(
        step.revision &&
          /^[0-9a-f]{64}$/.test(payload.evidence) &&
          same(payload, {
            ...key,
            revision: step.revision,
            evidence: payload.evidence,
          }),
      );
  }
  check(route && input && input[detail.input] === plan.caseId);
  async function settle(result: Execution) {
    for (let n = 0; n < 16 && result.status === "runnable"; n++)
      result = await client.resume(result.execution, signal, result.revision);
    return result;
  }
  await active();
  const task = await settle(
    await workspaceRead(
      client,
      { application: route.application, capability: route.capability, input },
      signal,
    ),
  );
  check(task.status === "waiting");
  const view = await client.presentation(task.execution, signal);
  const actions = view.actions.filter((a) => a.label === step.label);
  check(
    view.revision === task.revision &&
      actions.length === 1 &&
      !actions[0].text_input,
  );
  await active();
  const done = await settle(
    await client.performPresentationAction(
      task.execution,
      actions[0].reference,
      signal,
    ),
  );
  check(done.status === "completed");
}
