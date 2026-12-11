import type { Execution, FastgenticClient } from "./index.js";

export interface ScenarioAction {
  id: string;
  actor: string;
  prompt: string;
  pause: boolean;
  request:
    | {
        kind: "invoke";
        application: string;
        capability: string;
        input: unknown;
      }
    | { kind: "resume"; from: string };
  expected: Execution["status"][];
}
export interface ScenarioManifest {
  schema_version: 1;
  id: string;
  seed: string;
  reset_scope: "session-directory";
  fixture_notice: string;
  simulated_effects: string[];
  clock: "wall" | "bounded-test-profile";
  actors: { id: string; actions: string[] }[];
  actions: ScenarioAction[];
  max_actions: number;
  deadline_ms: number;
}
export interface ScenarioAudit {
  schema_version: 1;
  scenario: string;
  seed: string;
  action: string;
  actor: string;
  source: "synthetic-participant";
  phase: "intent" | "receipt" | "uncertain";
  timestamp: string;
  execution?: string;
  status?: Execution["status"];
  revision?: number;
}
const object = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);
const id = (v: unknown): v is string =>
  typeof v === "string" && /^[a-z][a-z0-9_-]{0,63}$/.test(v);
const keys = (v: Record<string, unknown>, names: string[]) =>
  Object.keys(v).sort().join(",") === names.sort().join(",");
const statuses = new Set([
  "runnable",
  "running",
  "waiting",
  "completed",
  "failed",
  "cancelled",
]);
export function parseScenario(value: unknown): ScenarioManifest {
  if (
    !object(value) ||
    !keys(value, [
      "schema_version",
      "id",
      "seed",
      "reset_scope",
      "fixture_notice",
      "simulated_effects",
      "clock",
      "actors",
      "actions",
      "max_actions",
      "deadline_ms",
    ]) ||
    value.schema_version !== 1 ||
    !id(value.id) ||
    typeof value.seed !== "string" ||
    value.seed.length > 128 ||
    !value.seed.length ||
    value.reset_scope !== "session-directory" ||
    typeof value.fixture_notice !== "string" ||
    !value.fixture_notice.length ||
    value.fixture_notice.length > 1024 ||
    !["wall", "bounded-test-profile"].includes(value.clock as string) ||
    !Array.isArray(value.simulated_effects) ||
    value.simulated_effects.length > 32 ||
    !value.simulated_effects.every(id) ||
    !Number.isSafeInteger(value.max_actions) ||
    (value.max_actions as number) < 1 ||
    (value.max_actions as number) > 128 ||
    !Number.isSafeInteger(value.deadline_ms) ||
    (value.deadline_ms as number) < 1000 ||
    (value.deadline_ms as number) > 3600000 ||
    !Array.isArray(value.actors) ||
    !value.actors.length ||
    value.actors.length > 16 ||
    !Array.isArray(value.actions) ||
    !value.actions.length ||
    value.actions.length > (value.max_actions as number)
  )
    throw new Error("Invalid scenario manifest");
  const actors = new Map<string, string[]>();
  for (const actor of value.actors) {
    if (
      !object(actor) ||
      !keys(actor, ["id", "actions"]) ||
      !id(actor.id) ||
      actors.has(actor.id) ||
      !Array.isArray(actor.actions) ||
      actor.actions.length > 128 ||
      !actor.actions.every(id) ||
      new Set(actor.actions).size !== actor.actions.length
    )
      throw new Error("Invalid scenario actor policy");
    actors.set(actor.id, actor.actions);
  }
  const seen = new Set<string>();
  for (const action of value.actions) {
    if (
      !object(action) ||
      !keys(action, [
        "id",
        "actor",
        "prompt",
        "pause",
        "request",
        "expected",
      ]) ||
      !id(action.id) ||
      seen.has(action.id) ||
      !id(action.actor) ||
      !actors.get(action.actor)?.includes(action.id) ||
      typeof action.prompt !== "string" ||
      !action.prompt.length ||
      action.prompt.length > 1024 ||
      typeof action.pause !== "boolean" ||
      !Array.isArray(action.expected) ||
      !action.expected.length ||
      action.expected.length > 6 ||
      !action.expected.every((s) => typeof s === "string" && statuses.has(s)) ||
      !object(action.request)
    )
      throw new Error("Invalid scenario action");
    const r = action.request;
    if (r.kind === "invoke") {
      if (
        !keys(r, ["kind", "application", "capability", "input"]) ||
        !id(r.application) ||
        !id(r.capability)
      )
        throw new Error("Invalid scenario invocation");
      const json = JSON.stringify(r.input);
      if (json === undefined || new TextEncoder().encode(json).length > 32768)
        throw new Error("Scenario input exceeds budget");
    } else if (
      r.kind !== "resume" ||
      !keys(r, ["kind", "from"]) ||
      !id(r.from) ||
      !seen.has(r.from)
    ) {
      throw new Error("Invalid scenario receipt reference");
    }
    seen.add(action.id);
  }
  if ([...actors.values()].flat().some((action) => !seen.has(action)))
    throw new Error("Unknown actor action");
  // Detach caller-owned objects so policy cannot change during a session.
  const copy = JSON.parse(JSON.stringify(value)) as ScenarioManifest;
  const freeze = (item: unknown): void => {
    if (item !== null && typeof item === "object") {
      Object.values(item).forEach(freeze);
      Object.freeze(item);
    }
  };
  freeze(copy);
  return copy;
}

/** Supporting demo controller. All authority remains with the authenticated SDK transport.
 * Audit callbacks must durably append before resolving. Unknown outcomes halt the session.
 */
export class ScenarioSession {
  readonly manifest: ScenarioManifest;
  private readonly receipts = new Map<string, Execution>();
  private readonly attempted = new Set<string>();
  private busy = false;
  private stopped = false;
  private readonly end: number;
  private paused = true;
  constructor(
    manifest: unknown,
    private readonly clients: ReadonlyMap<
      string,
      Pick<FastgenticClient, "invoke" | "resume">
    >,
    private readonly audit: (event: ScenarioAudit) => Promise<void>,
  ) {
    this.manifest = parseScenario(manifest);
    this.end = Date.now() + this.manifest.deadline_ms;
    for (const actor of this.manifest.actors)
      if (!clients.has(actor.id)) throw new Error("Scenario actor unavailable");
  }
  pause() {
    this.paused = true;
  }
  resume() {
    if (this.stopped) throw new Error("Scenario requires reconciliation");
    this.paused = false;
  }
  private record(
    action: ScenarioAction,
    phase: ScenarioAudit["phase"],
    receipt?: Execution,
  ) {
    return this.audit({
      schema_version: 1,
      scenario: this.manifest.id,
      seed: this.manifest.seed,
      action: action.id,
      actor: action.actor,
      source: "synthetic-participant",
      phase,
      timestamp: new Date().toISOString(),
      ...(receipt
        ? {
            execution: receipt.execution,
            status: receipt.status,
            revision: receipt.revision,
          }
        : {}),
    });
  }
  async act(actionId: string, signal?: AbortSignal): Promise<Execution> {
    if (
      this.busy ||
      this.stopped ||
      Date.now() >= this.end ||
      this.attempted.has(actionId)
    )
      throw new Error("Scenario action unavailable");
    const action = this.manifest.actions.find((a) => a.id === actionId);
    if (!action) throw new Error("Unknown scenario action");
    const client = this.clients.get(action.actor)!;
    const request = action.request;
    const original =
      request.kind === "resume" ? this.receipts.get(request.from) : undefined;
    if (
      request.kind === "resume" &&
      (!original || !["runnable", "waiting"].includes(original.status))
    )
      throw new Error("No resumable recorded execution");
    signal?.throwIfAborted();
    this.busy = true;
    const controller = new AbortController();
    const abort = () => controller.abort();
    signal?.addEventListener("abort", abort, { once: true });
    const timer = setTimeout(abort, Math.max(1, this.end - Date.now()));
    try {
      await this.record(action, "intent");
      this.attempted.add(actionId);
      controller.signal.throwIfAborted();
      const receipt =
        request.kind === "invoke"
          ? await client.invoke(request, controller.signal)
          : await client.resume(original!.execution, controller.signal);
      await this.record(action, "receipt", receipt);
      this.receipts.set(actionId, receipt);
      if (!action.expected.includes(receipt.status)) {
        this.stopped = true;
        throw new Error(
          "Scenario invariant failed: unexpected execution status",
        );
      }
      return receipt;
    } catch (error) {
      this.stopped = true;
      if (!this.receipts.has(actionId)) await this.record(action, "uncertain");
      throw error;
    } finally {
      clearTimeout(timer);
      signal?.removeEventListener("abort", abort);
      this.busy = false;
    }
  }
  async autoplay(signal?: AbortSignal, pauseMs = 0) {
    if (!Number.isSafeInteger(pauseMs) || pauseMs < 0 || pauseMs > 30000)
      throw new Error("Invalid scenario pause");
    for (const action of this.manifest.actions) {
      if (this.paused || signal?.aborted) return;
      if (this.receipts.has(action.id)) continue;
      if (action.pause) {
        this.pause();
        return;
      }
      await this.act(action.id, signal);
      if (pauseMs)
        await new Promise<void>((resolve) => {
          const done = () => {
            clearTimeout(timer);
            signal?.removeEventListener("abort", done);
            resolve();
          };
          const timer = setTimeout(done, pauseMs);
          signal?.addEventListener("abort", done, { once: true });
          if (signal?.aborted) done();
        });
    }
  }
  replay() {
    return {
      source: "recorded-replay" as const,
      scenario: this.manifest.id,
      seed: this.manifest.seed,
      receipts: [...this.receipts].map(([action, receipt]) => ({
        action,
        execution: receipt.execution,
        status: receipt.status,
        revision: receipt.revision,
      })),
    };
  }
}
