import {schedulePage,validControl,type ScheduleControl,type ScheduleStatus} from "./schedules.js";
export type {ScheduleStatus,SchedulePage,ScheduleControl,ScheduleItem} from "./schedules.js";
import { utf8ByteLength } from "./utf8.js";
export { utf8ByteLength } from "./utf8.js";

import { inspectEffects, type EffectInspection } from "./inspection.js";
// Wire shapes accepted by the signed Fastgentic AG-UI adapter.
export type AgentEvent =
  | { type: "RUN_STARTED" | "RUN_FINISHED"; threadId: string; runId: string }
  | { type: "TEXT_MESSAGE_START"; messageId: string; role: "assistant" }
  | { type: "TEXT_MESSAGE_CONTENT"; messageId: string; delta: string }
  | { type: "TEXT_MESSAGE_END"; messageId: string }
  | { type: "RUN_ERROR"; message: string }
  | {
      type: "STATE_SNAPSHOT";
      snapshot: Record<string, string | number | boolean | null>;
    };

export interface ClientOptions {
  endpoint: string;
  getAccessToken: () => Promise<string>;
  fetch?: typeof fetch;
  allowLocalHttp?: boolean;
}
export interface AgentInput {
  threadId: string;
  runId: string;
  text: string;
  stateSnapshots?: boolean;
}
export class FastgenticError extends Error {
  constructor(
    message: string,
    public readonly status?: number,
  ) {
    super(message);
  }
}

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function parseEvent(line: string): AgentEvent {
  const e: unknown = JSON.parse(line);
  if (record(e)) {
    switch (e.type) {
      case "RUN_STARTED":
      case "RUN_FINISHED":
        if (typeof e.threadId === "string" && typeof e.runId === "string")
          return { type: e.type, threadId: e.threadId, runId: e.runId };
        break;
      case "RUN_ERROR":
        if (typeof e.message === "string")
          return { type: e.type, message: e.message };
        break;
      case "STATE_SNAPSHOT": {
        if (!record(e.snapshot)) break;
        const fields = Object.entries(e.snapshot);
        if (
          fields.length > 32 ||
          utf8ByteLength(JSON.stringify(e.snapshot)) > 8192
        )
          break;
        const snapshot: Record<string, string | number | boolean | null> = {};
        for (const [key, value] of fields) {
          if (
            !/^[A-Za-z0-9_]{1,64}$/.test(key) ||
            ["__proto__", "prototype", "constructor"].includes(key) ||
            !(
              value === null ||
              typeof value === "boolean" ||
              (typeof value === "number" && Number.isFinite(value)) ||
              (typeof value === "string" &&
                utf8ByteLength(value) <= 2048)
            )
          )
            throw new FastgenticError("Invalid AG-UI snapshot field");
          snapshot[key] = value;
        }
        return { type: e.type, snapshot };
      }
      case "TEXT_MESSAGE_START":
        if (typeof e.messageId === "string" && e.role === "assistant")
          return { type: e.type, messageId: e.messageId, role: e.role };
        break;
      case "TEXT_MESSAGE_CONTENT":
        if (typeof e.messageId === "string" && typeof e.delta === "string")
          return { type: e.type, messageId: e.messageId, delta: e.delta };
        break;
      case "TEXT_MESSAGE_END":
        if (typeof e.messageId === "string")
          return { type: e.type, messageId: e.messageId };
    }
  }
  throw new FastgenticError("Invalid AG-UI event");
}

export type ExecutionStatus =
  "runnable" | "running" | "waiting" | "completed" | "cancelled" | "failed";
export interface Execution {
  execution: string;
  revision: number;
  status: ExecutionStatus;
  output_json: string | null;
  subscription: string | null;
  failure: string | null;
}
const executionId = /^[A-Za-z0-9_-]{1,160}$/;
function executionResult(value: unknown): Execution {
  if (
    !record(value) ||
    typeof value.execution !== "string" ||
    !executionId.test(value.execution) ||
    typeof value.revision !== "number" ||
    !Number.isSafeInteger(value.revision) ||
    value.revision < 0 ||
    ![
      "runnable",
      "running",
      "waiting",
      "completed",
      "cancelled",
      "failed",
    ].includes(String(value.status)) ||
    !["output_json", "subscription", "failure"].every(
      (k) => value[k] === null || typeof value[k] === "string",
    )
  )
    throw new FastgenticError("Invalid execution response");
  return {
    execution: value.execution,
    revision: value.revision,
    status: value.status as ExecutionStatus,
    output_json: value.output_json as string | null,
    subscription: value.subscription as string | null,
    failure: value.failure as string | null,
  };
}

function presentationActions(offered: unknown) {
  const actions: Array<{ id: string; label: string; reference: string; text_input?: unknown; sandbox_document?: unknown }> = [];
  if (!Array.isArray(offered) || offered.length > 32)
    throw new FastgenticError("Invalid presentation actions");
  const ids = new Set<string>();
  for (const action of offered) {
    if (
      !record(action) ||
      typeof action.id !== "string" ||
      action.id.length < 1 ||
      action.id.length > 64 ||
      ids.has(action.id) ||
      typeof action.label !== "string" ||
      !action.label.trim() ||
      action.label.length > 120 ||
      typeof action.reference !== "string" ||
      !/^[0-9a-f]{64}$/.test(action.reference)
    )
      throw new FastgenticError("Invalid presentation action");
    ids.add(action.id);
    actions.push({ id: action.id, label: action.label, reference: action.reference,
      ...(action.text_input === undefined ? {} : { text_input: action.text_input }),
      ...(action.sandbox_document === undefined ? {} : { sandbox_document: action.sandbox_document }),
    });
  }
  return actions;
}

type ObservationItem = { reference: string; label: string };

function observationItems(value: unknown): ObservationItem[] {
  if (!Array.isArray(value) || value.length > 8)
    throw new FastgenticError("Invalid presentation metadata");
  return value.map((item: unknown) => {
    if (!record(item) || typeof item.reference !== "string" ||
        !/^[A-Za-z0-9_-]{1,64}$/.test(item.reference) ||
        typeof item.label !== "string" || !item.label.trim() || item.label.length > 120)
      throw new FastgenticError("Invalid presentation metadata item");
    return { reference: item.reference, label: item.label };
  });
}

type ExecutionObservationEvent =
  | AgentEvent
  | { type: "CUSTOM"; name: "fastgentic.transition.v1" | "fastgentic.action-result.v1" | "fastgentic.tool-activity.v1";
      value: { id: string; kind: string; revision: number } }
  | { type: "CUSTOM"; name: "fastgentic.citations.v1" | "fastgentic.notifications.v1"; value: ObservationItem[] }
  | { type: "CUSTOM"; name: "fastgentic.presentation.v1"; value: ReturnType<typeof parsePresentation> }
  | { type: "CUSTOM"; name: "fastgentic.human-task.v1"; value: ReturnType<typeof presentationActions> };

function parsePresentation(value: unknown, execution: string) {
  if (
    !record(value) ||
    value.execution !== execution ||
    typeof value.application_digest !== "string" ||
    !/^[0-9a-f]{64}$/.test(value.application_digest) ||
    (value.spec !== null && !record(value.spec))
  )
    throw new FastgenticError("Invalid execution presentation");
  const { revision, patches } = value;
  if (
    (revision !== undefined &&
      (typeof revision !== "number" ||
        !Number.isSafeInteger(revision) ||
        revision < 0)) ||
    (patches !== undefined &&
      (revision === undefined ||
        !Array.isArray(patches) ||
        patches.length > 32 ||
        !patches.every(
          (patch) =>
            record(patch) &&
            patch.op === "replace" &&
            typeof patch.path === "string" &&
            patch.path.length <= 128 &&
            typeof patch.value === "string" &&
            utf8ByteLength(patch.value) <= 2000,
        )))
  )
    throw new FastgenticError("Invalid execution presentation patch");
  const actions = presentationActions(value.actions ?? []);
  return {
    applicationDigest: value.application_digest,
    spec: record(value.spec) && record(value.spec.spec) ? value.spec.spec : value.spec,
    revision,
    patches: patches ?? [],
    actions,
    citations: observationItems(value.citations ?? []),
    notifications: observationItems(value.notifications ?? []),
  };
}

export class FastgenticClient {
  private readonly endpoint: URL;
  private pendingToken?: Promise<string>;
  constructor(private readonly options: ClientOptions) {
    this.endpoint = new URL(options.endpoint);
    const local = ["localhost", "127.0.0.1", "[::1]"].includes(
      this.endpoint.hostname,
    );
    if (
      this.endpoint.username ||
      this.endpoint.password ||
      this.endpoint.search ||
      this.endpoint.hash ||
      !(
        this.endpoint.protocol === "https:" ||
        (options.allowLocalHttp && local && this.endpoint.protocol === "http:")
      )
    )
      throw new FastgenticError(
        "Expected HTTPS or explicitly enabled loopback HTTP",
      );
    if (!this.endpoint.pathname.endsWith("/")) this.endpoint.pathname += "/";
  }

  private token() {
    this.pendingToken ??= Promise.resolve()
      .then(this.options.getAccessToken)
      .finally(() => {
        this.pendingToken = undefined;
      });
    return this.pendingToken;
  }

  invoke(
    request: {
      application: string;
      capability: string;
      input: unknown;
      idempotencyKey?: string;
    },
    signal?: AbortSignal,
  ): Promise<Execution> {
    for (const name of [request.application, request.capability])
      if (!/^[a-z][a-z0-9_-]{0,63}$/.test(name))
        throw new FastgenticError("Invalid public capability name");
    const { idempotencyKey } = request;
    if (idempotencyKey !== undefined && !/^[!-~]{1,128}$/.test(idempotencyKey))
      throw new FastgenticError("Invalid idempotency key");
    return this.executionPost(
      "invoke/" + request.application + "." + request.capability,
      request.input,
      signal,
      idempotencyKey,
    );
  }
  /** Read an existing assignment for this principal. Never starts or resumes work. */
  async lookupAssignment(
    request: { application: string; capability: string; input: unknown },
    signal?: AbortSignal,
  ): Promise<Execution | null> {
    for (const name of [request.application, request.capability])
      if (!/^[a-z][a-z0-9_-]{0,63}$/.test(name))
        throw new FastgenticError("Invalid public capability name");
    const saved = await this.postJson(
      "assignment/" + request.application + "." + request.capability,
      request.input,
      signal,
    );
    return saved === null ? null : executionResult(saved);
  }

  /** Store a small attachment through an explicitly authorized artifact capability. */
  async putAttachment(
    source: { application: string; capability: string },
    file: File,
    signal?: AbortSignal,
  ): Promise<{ reference: string; name: string }> {
    if (signal?.aborted || file.size < 1 || file.size > 2048 ||
        !file.name.trim() || file.name.length > 256 || /[\x00-\x1f\x7f]/.test(file.name))
      throw new FastgenticError("Invalid attachment");
    const bytes = await file.arrayBuffer();
    const hex = (value: ArrayBuffer) => Array.from(new Uint8Array(value), byte =>
      byte.toString(16).padStart(2, "0")).join("");
    const expected = hex(await crypto.subtle.digest("SHA-256", bytes));
    let result = await this.invoke({
      ...source,
      input: { data_hex: hex(bytes) },
      idempotencyKey: "attachment-" + expected,
    }, signal);
    for (let step = 0; result.status === "runnable" && step < 4; step++) {
      result = await this.resume(result.execution, signal, result.revision);
    }
    if (result.status !== "completed" || result.output_json === null)
      throw new FastgenticError("Attachment storage did not complete");
    const receipt: unknown = JSON.parse(result.output_json);
    if (!record(receipt) || receipt.digest !== expected || receipt.bytes !== bytes.byteLength)
      throw new FastgenticError("Attachment receipt mismatch");
    return { reference: expected, name: file.name };
  }
  /** Submit PMD or an exact pre-attested revision to an open request. */
  async submitArtifact(
    request: { caseId: string; requestId: string; assignedRevision?: true },
    file: Blob,
    signal?: AbortSignal,
  ): Promise<{ digest: string; bytes: number }> {
    const maxBytes = 256 * 1024;
    const validId = (id: string) =>
      utf8ByteLength(id) >= 1 && utf8ByteLength(id) <= 128 && !/[\x00-\x1f\x7f-\x9f]/.test(id);
    if (
      signal?.aborted || file.size < 1 || file.size > maxBytes ||
      !validId(request.caseId) || !validId(request.requestId)
    ) throw new FastgenticError("Invalid document submission");
    const bytes = new Uint8Array(await file.arrayBuffer());
    let binary = "";
    for (let offset = 0; offset < bytes.length; offset += 8192) {
      binary += String.fromCharCode(...bytes.subarray(offset, offset + 8192));
    }
    const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
    const digest = Array.from(hash, byte => byte.toString(16).padStart(2, "0")).join("");
    const receipt = await this.postJson("artifact-upload", {
      case_id: request.caseId,
      request_id: request.requestId,
      ...(request.assignedRevision ? {assigned_revision: true} : {}),
      content: btoa(binary),
    }, signal, undefined, Math.ceil(maxBytes / 3) * 4 + 2048);
    if (!record(receipt) || receipt[request.assignedRevision ? "digest" : "pmd_sha256"] !== digest || receipt.byte_count !== bytes.length) {
      throw new FastgenticError("Document submission receipt mismatch");
    }
    return { digest, bytes: bytes.length };
  }

  /** Fetch a bounded artifact through the workspace's signed authorization route. */
  async readArtifact(
    input: Record<string, unknown>,
    mediaType: "application/vnd.openxmlformats-officedocument.wordprocessingml.document" | "image/svg+xml" | "application/pdf" | "text/plain" | "text/html",
    signal?: AbortSignal,
  ): Promise<Blob> {
    const body = JSON.stringify(input);
    if (utf8ByteLength(body) > 8192) throw new FastgenticError("Invalid artifact request");
    const deadline = AbortSignal.timeout(190000);
    const requestSignal = signal ? AbortSignal.any([signal, deadline]) : deadline;
    const token = await this.token();
    if (!token || /[\r\n]/.test(token)) throw new FastgenticError("Access token unavailable");
    const response = await (this.options.fetch ?? fetch)(new URL("artifact", this.endpoint), {
      method: "POST", redirect: "error", credentials: "omit",
      headers: { Authorization: "Bearer " + token, "Content-Type": "application/json" },
      body, signal: requestSignal,
    });
    if (!response.ok) throw new FastgenticError("Artifact unavailable", response.status);
    if (response.headers.get("content-type") !== mediaType || !response.body)
      throw new FastgenticError("Invalid artifact response");
    const reader = response.body.getReader();
    const chunks: ArrayBuffer[] = [];
    let size = 0;
    try {
      while (true) {
        const { done, value } = await reader.read();
        if (done) break;
        size += value.byteLength;
        if (size > 4 * 1024 * 1024) {
          await reader.cancel();
          throw new FastgenticError("Artifact exceeds size limit");
        }
        chunks.push(Uint8Array.from(value).buffer);
      }
    } finally {
      reader.releaseLock();
    }
    if (!size) throw new FastgenticError("Empty artifact");
    return new Blob(chunks, { type: mediaType });
  }

  async recordPage(
    source: { application: string; capability: string; applicationDigest: string },
    after: number,
    signal?: AbortSignal,
  ): Promise<{ rows: unknown[]; next: number | null }> {
    if (!Number.isSafeInteger(after) || after < 0 ||
        !/^[0-9a-f]{64}$/.test(source.applicationDigest) ||
        ![source.application, source.capability].every(name => /^[a-z][a-z0-9_-]{0,63}$/.test(name)))
      throw new FastgenticError("Invalid record page binding");
    const run = await this.executionPost(
      "record-page/" + source.application + "." + source.capability,
      { after, application_digest: source.applicationDigest },
      signal,
    );
    if (run.status !== "completed" || !run.output_json)
      throw new FastgenticError("Record query did not complete");
    const page: unknown = JSON.parse(run.output_json);
    if (!record(page) || !Array.isArray(page.rows) || page.rows.length > 25 ||
        !(page.next === null || (typeof page.next === "number" &&
          Number.isSafeInteger(page.next) && page.next > after && page.rows.length > 0)))
      throw new FastgenticError("Invalid record page");
    return { rows: page.rows, next: page.next };
  }

  async resume(execution: string, signal?: AbortSignal, revision?: number): Promise<Execution> {
    if (!executionId.test(execution) ||
        (revision !== undefined && (!Number.isSafeInteger(revision) || revision < 0)))
      throw new FastgenticError("Invalid execution resume");
    const result = await this.executionPost(
      "resume", { execution, ...(revision === undefined ? {} : { revision }) }, signal,
    );
    if (result.execution !== execution)
      throw new FastgenticError("Execution identity mismatch");
    return result;
  }
  async conversation(conversation: string, after: string | null = null, signal?: AbortSignal) {
    if (!executionId.test(conversation) || (after !== null && !executionId.test(after)))
      throw new FastgenticError("Invalid conversation reference");
    const page = await this.postJson("conversation", { conversation, after }, signal);
    if (
      !record(page) ||
      page.version !== 1 ||
      page.conversation !== conversation ||
      typeof page.application_digest !== "string" ||
      !/^[0-9a-f]{64}$/.test(page.application_digest) ||
      typeof page.more !== "boolean" ||
      !Array.isArray(page.turns) ||
      page.turns.length > 16 ||
      (page.more && page.turns.length !== 16)
    )
      throw new FastgenticError("Invalid conversation page");
    const ids = new Set([after]);
    const turns = page.turns.map((turn: unknown) => {
      if (!record(turn))
        throw new FastgenticError("Invalid conversation turn");
      const { execution, status, revision } = executionResult({
        ...turn, subscription: null, failure: null, output_json: null,
      });
      if (
        ids.has(execution) ||
        turn.input_reference !== `${execution}:input` ||
        turn.output_reference !== (status === "completed" ? `${execution}:output` : null)
      )
        throw new FastgenticError("Invalid conversation message reference");
      ids.add(execution);
      return { execution, status, revision, inputReference: turn.input_reference,
        outputReference: turn.output_reference };
    });
    const cursor = turns.at(-1)?.execution ?? after;
    if (cursor !== page.cursor ||
        (after === null && turns[0]?.execution !== conversation))
      throw new FastgenticError("Conversation cursor mismatch");
    return { applicationDigest: page.application_digest, cursor,
      more: page.more, turns };
  }

  async conversationMessage(conversation: string, reference: string, signal?: AbortSignal) {
    if (!executionId.test(conversation) || !/^[A-Za-z0-9_-]{1,160}:(input|output)$/.test(reference))
      throw new FastgenticError("Invalid message reference");
    const value = await this.postJson("conversation-message", { conversation, reference }, signal);
    if (!record(value) || value.version !== 1 || value.conversation !== conversation ||
        value.reference !== reference ||
        (value.content_json !== null && typeof value.content_json !== "string"))
      throw new FastgenticError("Invalid conversation message");
    return value.content_json;
  }

  async submitTurn(conversation: string, alias: string, key: string, input: unknown, signal?: AbortSignal) {
    if (!executionId.test(conversation) || !alias || alias.length > 128 || !/^[A-Za-z0-9_-]{1,128}$/.test(key) || input === undefined)
      throw new FastgenticError("Invalid conversation turn");
    return this.executionPost("conversation-turn", { conversation, alias, key, input }, signal);
  }

  async executionState(
    execution: string,
    after: number | null = null,
    signal?: AbortSignal,
  ) {
    if (
      !executionId.test(execution) ||
      (after !== null && (!Number.isSafeInteger(after) || after < 0))
    )
      throw new FastgenticError("Invalid execution state cursor");
    const value = await this.postJson(
      "execution-state",
      { execution, after },
      signal,
    );
    if (
      !record(value) ||
      value.version !== 1 ||
      value.execution !== execution ||
      typeof value.application_digest !== "string" ||
      !/^[0-9a-f]{64}$/.test(value.application_digest) ||
      typeof value.cursor !== "number" ||
      !Number.isSafeInteger(value.cursor) ||
      value.cursor < (after ?? 0) ||
      (value.redacted !== undefined && typeof value.redacted !== "boolean") ||
      (value.snapshot === null) !== (after === value.cursor && value.redacted !== true)
    )
      throw new FastgenticError("Invalid execution state");
    const snapshot =
      value.snapshot === null ? null : executionResult(value.snapshot);
    if (
      snapshot &&
      (snapshot.execution !== execution ||
        snapshot.revision !== value.cursor ||
        (value.redacted === true && snapshot.output_json !== null))
    )
      throw new FastgenticError("Execution state identity mismatch");
    return {
      applicationDigest: value.application_digest,
      cursor: value.cursor,
      snapshot,
    };
  }

  async presentation(execution: string, signal?: AbortSignal) {
    if (!executionId.test(execution))
      throw new FastgenticError("Invalid execution identifier");
    const value = await this.postJson("presentation", { execution }, signal);
    return parsePresentation(value, execution);
  }

  async presentationActions(execution: string, signal?: AbortSignal) {
    if (!executionId.test(execution))
      throw new FastgenticError("Invalid execution identifier");
    const value = await this.postJson("presentation-actions", { execution }, signal);
    if (!record(value) || value.execution !== execution ||
        typeof value.revision !== "number" || !Number.isSafeInteger(value.revision) || value.revision < 0)
      throw new FastgenticError("Invalid presentation action receipt");
    return { revision: value.revision, actions: presentationActions(value.actions) };
  }

  /** Only current, authorized actions from the caller's bounded candidate set. */
  async presentationOffers(executions: readonly string[], signal?: AbortSignal) {
    if (!Array.isArray(executions) || executions.length < 1 || executions.length > 24 ||
        executions.some(id => typeof id !== "string" || !executionId.test(id)) ||
        new Set(executions).size !== executions.length)
      throw new FastgenticError("Invalid presentation candidates");
    const remaining = new Set(executions);
    const value = await this.postJson("presentation-actions", { executions }, signal);
    if (!record(value) || !Array.isArray(value.offers) || value.offers.length > remaining.size)
      throw new FastgenticError("Invalid presentation offers");
    return value.offers.map((offer: unknown) => {
      if (!record(offer) || typeof offer.execution !== "string" || !remaining.delete(offer.execution) ||
          typeof offer.revision !== "number" || !Number.isSafeInteger(offer.revision) || offer.revision < 0)
        throw new FastgenticError("Invalid presentation offer");
      const actions = presentationActions(offer.actions);
      if (!actions.length) throw new FastgenticError("Empty presentation offer");
      return { execution: offer.execution, revision: offer.revision, actions };
    });
  }

  /** Discover current offers without sending execution IDs or a principal. */
  async assignedOffers(route: string, subscription: string, signal?: AbortSignal) {
    if (![route, subscription].every(key => typeof key === "string" && /^[A-Za-z0-9_-]{1,64}$/.test(key)))
      throw new FastgenticError("Invalid assignment filter");
    const value = await this.postJson("presentation-actions", { executions: { route, subscription } }, signal);
    if (!record(value) || !Array.isArray(value.offers) || value.offers.length > 24)
      throw new FastgenticError("Invalid assignment list");
    const seen = new Set<string>();
    return value.offers.map((offer: unknown) => {
      if (!record(offer) || typeof offer.execution !== "string" || !executionId.test(offer.execution) ||
          seen.has(offer.execution) || typeof offer.submitter !== "string" || !executionId.test(offer.submitter) ||
          typeof offer.revision !== "number" || !Number.isSafeInteger(offer.revision) || offer.revision < 0)
        throw new FastgenticError("Invalid assigned offer");
      seen.add(offer.execution);
      const actions = presentationActions(offer.actions);
      if (!actions.length) throw new FastgenticError("Empty assigned offer");
      return { execution: offer.execution, submitter: offer.submitter, revision: offer.revision, actions };
    });
  }

  async performPresentationAction(
    execution: string,
    reference: string,
    signal?: AbortSignal,
    text?: string,
  ): Promise<Execution> {
    if (!executionId.test(execution) || !/^[0-9a-f]{64}$/.test(reference))
      throw new FastgenticError("Invalid presentation action reference");
    const result = await this.executionPost(
      "presentation-action",
      { execution, reference, ...(text === undefined ? {} : { text }) },
      signal,
    );
    if (result.execution !== execution)
      throw new FastgenticError("Presentation action identity mismatch");
    return result;
  }

  async delegate(scopes: readonly string[], signal?: AbortSignal) {
    if (
      !scopes.length ||
      scopes.length > 128 ||
      new Set(scopes).size !== scopes.length ||
      !scopes.every(
        (s) => typeof s === "string" && s.length > 0 && s.length <= 256,
      )
    )
      throw new FastgenticError("Invalid delegation scopes");
    const result = await this.postJson("identity/delegate", { scopes }, signal);
    if (
      !record(result) ||
      result.contract_version !== 1 ||
      typeof result.tenant !== "string" ||
      typeof result.actor !== "string" ||
      !Number.isSafeInteger(result.expires_unix_ms) ||
      typeof result.expires_unix_ms !== "number" ||
      result.expires_unix_ms <= Date.now() ||
      !Array.isArray(result.scopes) ||
      result.scopes.length !== scopes.length ||
      !scopes.every(
        (s) => result.scopes instanceof Array && result.scopes.includes(s),
      )
    )
      throw new FastgenticError("Invalid delegation receipt");
    return {
      tenant: result.tenant,
      actor: result.actor,
      scopes: [...scopes],
      expires: result.expires_unix_ms,
    };
  }
  /** Installed synthetic sessions accept only controls for the current revision. */
  async rehearsal(
    request: {
      op: "join" | "start" | "interactive" | "pause" | "resume" | "choose";
      revision?: number;
      choice?: number;
    },
    signal?: AbortSignal,
  ) {
    const v = await this.postJson("rehearsal", request, signal);
    if (
      !record(v) ||
      !Number.isSafeInteger(v.revision) ||
      !Number.isSafeInteger(v.index) ||
      Number(v.revision) < 0 ||
      Number(v.index) < 0 ||
      Number(v.index) > 64 ||
      typeof v.phase !== "string" ||
      ![
        "ready",
        "starting",
        "active",
        "held",
        "complete",
        "paused",
        "resuming",
        "pausing",
        "stopped",
      ].includes(v.phase) ||
      typeof v.interactive !== "boolean" ||
      typeof v.busy !== "boolean" ||
      !Array.isArray(v.history) ||
      !v.history.every((t) => typeof t === "string") ||
      (v.hold !== null && typeof v.hold !== "string")
    )
      throw new FastgenticError("Invalid rehearsal receipt");
    return {
      revision: Number(v.revision),
      index: Number(v.index),
      phase: v.phase,
      interactive: v.interactive,
      busy: v.busy,
      history: v.history as string[],
      hold: v.hold ?? undefined,
    };
  }

  async identity(signal?: AbortSignal): Promise<string> {
    const reply = await this.postJson("whoami", {}, signal);
    if (
      !record(reply) ||
      typeof reply.identity !== "string" ||
      !/^[a-zA-Z][a-zA-Z0-9_-]{0,63}$/.test(reply.identity)
    )
      throw new FastgenticError("Invalid workspace identity");
    return reply.identity;
  }

  async logout(signal?: AbortSignal): Promise<void> {
    await this.postJson("logout", {}, signal);
  }

  async discover(signal?: AbortSignal): Promise<readonly string[]> {
    const value = await this.postJson("discover", {}, signal);
    if (
      !record(value) ||
      value.protocol !== 1 ||
      !Array.isArray(value.capabilities) ||
      value.capabilities.length > 128 ||
      !value.capabilities.every(
        (c) =>
          typeof c === "string" &&
          /^[a-z][a-z0-9_-]{0,63}\.[a-z][a-z0-9_-]{0,63}$/.test(c),
      ) ||
      new Set(value.capabilities).size !== value.capabilities.length
    )
      throw new FastgenticError("Invalid capability discovery response");
    return Object.freeze([...value.capabilities]);
  }

  async negotiate(
    components: readonly string[],
    signal?: AbortSignal,
  ): Promise<readonly string[]> {
    if (
      components.length > 64 ||
      !components.every((c) =>
        /^[A-Z][A-Za-z0-9]{0,63}@[1-9][0-9]{0,5}$/.test(c),
      )
    )
      throw new FastgenticError("Invalid installed catalogue");
    const offered = new Set(components);
    const value = await this.postJson(
      "session",
      { protocol: 1, components: [...offered] },
      signal,
    );
    if (
      !record(value) ||
      value.protocol !== 1 ||
      !Array.isArray(value.components) ||
      value.components.length === 0 ||
      value.components.length > offered.size ||
      !value.components.every((c) => typeof c === "string" && offered.has(c)) ||
      new Set(value.components).size !== value.components.length
    )
      throw new FastgenticError("Incompatible session catalogue");
    return Object.freeze([...value.components]);
  }
  async inspectEffects(
    execution: string,
    signal?: AbortSignal,
    maxPages = 16,
  ): Promise<EffectInspection> {
    if (!executionId.test(execution))
      throw new FastgenticError("Invalid execution identifier");
    return inspectEffects(
      (query, pageSignal) =>
        this.postJson(
          "effects",
          {
            execution: query.execution,
            after: query.after ?? null,
          },
          pageSignal,
        ),
      execution,
      signal ?? new AbortController().signal,
      maxPages,
    );
  }

  async history(
    execution: string,
    after: string | null = null,
    signal?: AbortSignal,
  ) {
    return this.readTransitions("history", execution, after, signal);
  }

  async executionTransitions(
    execution: string,
    after: string | null = null,
    signal?: AbortSignal,
  ) {
    return this.readTransitions(
      "execution-transitions",
      execution,
      after,
      signal,
    );
  }

  private async readTransitions(
    path: "history" | "execution-transitions",
    execution: string,
    after: string | null,
    signal?: AbortSignal,
    includePresentation = false,
  ) {
    if (
      !executionId.test(execution) ||
      (after !== null && (typeof after !== "string" || after.length > 256))
    )
      throw new FastgenticError("Invalid history cursor");
    const page = await this.postJson(path, {
      execution, after, ...(includePresentation ? { include_presentation: true } : {}),
    }, signal);
    return this.transitionPage(page, path, execution, after, includePresentation);
  }

  private transitionPage(
    page: unknown,
    path: "history" | "execution-transitions",
    execution: string,
    after: string | null,
    includePresentation: boolean,
  ) {
    if (
      !record(page) ||
      typeof page.more !== "boolean" ||
      typeof page.reset !== "boolean" ||
      (page.caught_up !== undefined && typeof page.caught_up !== "boolean") ||
      !(
        page.cursor === null ||
        (typeof page.cursor === "string" && page.cursor.length <= 256)
      ) ||
      !Array.isArray(page.events) ||
      page.events.length > 16 ||
      (page.reset && (page.events.length || page.more))
    )
      throw new FastgenticError("Invalid history page");
    const digest = page.application_digest;
    if (
      path === "execution-transitions" &&
      (page.version !== 1 ||
        typeof digest !== "string" ||
        !/^[0-9a-f]{64}$/.test(digest))
    )
      throw new FastgenticError("Invalid execution transition version");
    const snapshot = executionResult(page.snapshot);
    if (snapshot.execution !== execution)
      throw new FastgenticError("History identity mismatch");
    const ids = new Set<string>();
    let revision = 0;
    const events = page.events.map((event: unknown) => {
      if (
        !record(event) ||
        typeof event.id !== "string" ||
        !event.id.startsWith(execution + ":") ||
        ids.has(event.id) ||
        event.id === after ||
        typeof event.kind !== "string" ||
        typeof event.revision !== "number" ||
        !Number.isSafeInteger(event.revision) ||
        event.revision < revision ||
        event.revision > snapshot.revision
      )
        throw new FastgenticError("Invalid history event");
      ids.add(event.id);
      revision = event.revision;
      return { id: event.id, kind: event.kind, revision };
    });
    if (
      (!page.reset && (events.at(-1)?.id ?? after) !== page.cursor) ||
      (page.more && !events.length)
    )
      throw new FastgenticError("History cursor mismatch");
    const presentation = includePresentation && !page.more
      ? parsePresentation(page.presentation, execution)
      : null;
    if (presentation && (presentation.applicationDigest !== digest ||
        presentation.revision !== snapshot.revision))
      throw new FastgenticError("Execution presentation identity mismatch");
    return {
      snapshot,
      events,
      cursor: page.cursor,
      more: page.more,
      reset: page.reset,
      presentation,
      caughtUp: page.caught_up !== false,
      ...(path === "execution-transitions" && typeof digest === "string"
        ? { applicationDigest: digest }
        : {}),
    };
  }

  async *subscribe(
    execution: string,
    {
      after = null,
      signal,
      source = "history",
      includePresentation = false,
    }: {
      after?: string | null;
      signal?: AbortSignal;
      source?: "history" | "journal";
      includePresentation?: boolean;
    } = {},
  ) {
    let cursor = after;
    let applicationDigest: string | undefined;
    let failures = 0;
    while (!signal?.aborted) {
      try {
        const page =
          source === "journal"
            ? await this.readTransitions("execution-transitions", execution, cursor, signal, includePresentation)
            : await this.history(execution, cursor, signal);
        if (source === "journal") {
          if (applicationDigest !== undefined && applicationDigest !== page.applicationDigest)
            throw new FastgenticError("Execution transition artifact changed");
          applicationDigest = page.applicationDigest;
        }
        failures = 0;
        cursor = page.cursor;
        yield page;
        if (
          !page.more && page.caughtUp &&
          ["completed", "failed", "cancelled"].includes(page.snapshot.status)
        )
          return;
        if (page.more) continue;
      } catch (error) {
        if (
          signal?.aborted ||
          ++failures > 3 ||
          !(
            error instanceof TypeError ||
            (error instanceof FastgenticError &&
              [429, 503, 504].includes(error.status ?? 0))
          )
        )
          throw error;
      }
      // Only repeat the read-only observation. Wake promptly on unmount or logout.
      await new Promise<void>((resolve, reject) => {
        const delay = setTimeout(
          () => {
            signal?.removeEventListener("abort", abort);
            resolve();
          },
          Math.min(8000, 500 * 2 ** failures) + Math.floor(Math.random() * 250),
        );
        function abort() {
          clearTimeout(delay);
          reject(new FastgenticError("Subscription disconnected"));
        }
        if (signal?.aborted) abort();
        else signal?.addEventListener("abort", abort, { once: true });
      });
    }
  }

  private async *streamJournal(
    execution: string, after: string | null, outerSignal?: AbortSignal,
  ) {
    if (!executionId.test(execution) || (after !== null && (typeof after !== "string" || after.length > 256)))
      throw new FastgenticError("Invalid history cursor");
    let cursor = after;
    let failures = 0;
    let digest: string | undefined;
    while (!outerSignal?.aborted) {
      const controller = new AbortController();
      const signal = AbortSignal.any([
        controller.signal, AbortSignal.timeout(200_000),
        ...(outerSignal ? [outerSignal] : []),
      ]);
      try {
        const interrupted = new Promise<never>((_, reject) => {
          const abort = () => reject(new TypeError("Journal connection closed"));
          if (signal.aborted) abort();
          else signal.addEventListener("abort", abort, { once: true });
        });
        const token = await Promise.race([this.token(), interrupted]);
        if (!token || /[\r\n]/.test(token))
          throw new FastgenticError("Access token unavailable");
        const response = await (this.options.fetch ?? fetch)(new URL("execution-transitions", this.endpoint), {
          method: "POST", redirect: "error", credentials: "omit", signal,
          headers: { Authorization: "Bearer " + token, "Content-Type": "application/json", Accept: "application/x-ndjson" },
          body: JSON.stringify({ execution, after: cursor, include_presentation: true }),
        });
        if (!response.ok) throw new FastgenticError("Journal request rejected", response.status);
        const mime = response.headers.get("content-type")?.split(";")[0];
        // Older gateways return the ordinary journal page to the negotiation request.
        if (mime === "application/json") {
          await response.body?.cancel();
          for await (const page of this.subscribe(execution, {
            after: cursor, signal: outerSignal, source: "journal", includePresentation: true,
          })) {
            if (digest !== undefined && digest !== page.applicationDigest)
              throw new FastgenticError("Execution transition artifact changed");
            digest = page.applicationDigest;
            yield page;
          }
          return;
        }
        if (mime !== "application/x-ndjson" || !response.body)
          throw new FastgenticError("Invalid journal transport");
        const reader = response.body.getReader();
        const decoder = new TextDecoder("utf-8", { fatal: true });
        let buffer = "", bytes = 0, frames = 0;
        try {
          while (!signal.aborted) {
            const { done, value } = await reader.read();
            if (done) break;
            bytes += value.byteLength;
            if (bytes > 3_145_728) throw new FastgenticError("Journal stream exceeds budget");
            buffer += decoder.decode(value, { stream: true });
            let end: number;
            while ((end = buffer.indexOf("\n")) >= 0) {
              if (end > 262_144 || ++frames > 12)
                throw new FastgenticError("Journal frame exceeds budget");
              const page = this.transitionPage(JSON.parse(buffer.slice(0, end)), "execution-transitions", execution, cursor, true);
              buffer = buffer.slice(end + 1);
              if (digest !== undefined && digest !== page.applicationDigest)
                throw new FastgenticError("Execution transition artifact changed");
              digest = page.applicationDigest;
              cursor = page.cursor;
              failures = 0;
              yield page;
              if (!page.more && page.caughtUp && ["completed", "failed", "cancelled"].includes(page.snapshot.status))
                return;
            }
            if (buffer.length > 262_144) throw new FastgenticError("Journal frame exceeds budget");
          }
          if (outerSignal?.aborted) return;
          if (buffer + decoder.decode() || !frames)
            throw new TypeError("Journal connection ended early");
        } finally {
          reader.releaseLock();
        }
      } catch (error) {
        controller.abort();
        if (outerSignal?.aborted) return;
        if (++failures > 3 || !(error instanceof TypeError ||
            (error instanceof FastgenticError && [429, 503, 504].includes(error.status ?? 0))))
          throw error;
        await new Promise<void>(resolve => setTimeout(resolve, Math.min(4000, 400 * 2 ** failures)));
      } finally {
        controller.abort();
      }
    }
  }

  async *observeExecution(
    execution: string,
    { after = null, signal, transport = "poll" }: {
      after?: string | null; signal?: AbortSignal; transport?: "poll" | "stream";
    } = {},
  ) {
    let previousSnapshot: string | undefined;
    const pages = transport === "stream" ? this.streamJournal(execution, after, signal)
      : this.subscribe(execution, { after, signal, source: "journal", includePresentation: true });
    for await (const page of pages) {
      const fingerprint = JSON.stringify([page.snapshot, page.presentation]);
      const snapshotChanged = page.reset || fingerprint !== previousSnapshot;
      const synchronized = !page.more && page.caughtUp;
      if (snapshotChanged && synchronized) previousSnapshot = fingerprint;
      if (page.events.length || page.reset || (snapshotChanged && synchronized)) {
        const events: ExecutionObservationEvent[] = page.events.map((value) => ({
          type: "CUSTOM",
          name: value.kind === "event-delivered" ? "fastgentic.action-result.v1" :
            value.kind.startsWith("effect-") ? "fastgentic.tool-activity.v1" : "fastgentic.transition.v1",
          value,
        }));
        if (snapshotChanged && synchronized) {
          const { snapshot, presentation } = page;
          if (snapshot.output_json !== null) {
            const messageId = `${execution}:output`;
            events.push(
              { type: "TEXT_MESSAGE_START", messageId, role: "assistant" },
              { type: "TEXT_MESSAGE_CONTENT", messageId, delta: snapshot.output_json },
              { type: "TEXT_MESSAGE_END", messageId },
            );
          }
          events.push({ type: "STATE_SNAPSHOT", snapshot: { status: snapshot.status, revision: snapshot.revision } });
          if (presentation) {
            events.push({ type: "CUSTOM", name: "fastgentic.presentation.v1", value: presentation });
            if (presentation.actions.length)
              events.push({ type: "CUSTOM", name: "fastgentic.human-task.v1", value: presentation.actions });
            if (presentation.citations.length)
              events.push({ type: "CUSTOM", name: "fastgentic.citations.v1", value: presentation.citations });
            if (presentation.notifications.length)
              events.push({ type: "CUSTOM", name: "fastgentic.notifications.v1", value: presentation.notifications });
          }
        }
        yield {
          version: 1 as const,
          execution,
          applicationDigest: page.applicationDigest,
          cursor: page.cursor,
          reset: page.reset,
          transitions: page.events,
          events,
          snapshot: snapshotChanged && synchronized ? page.snapshot : null,
          presentation: snapshotChanged && synchronized ? page.presentation : null,
          fallback: snapshotChanged && synchronized ? page.snapshot.output_json : null,
        };
      }
    }
  }

  async schedules(signal?:AbortSignal) {
    const data=await this.postJson("schedules",{op:"list"},signal);
    if (!schedulePage(data)) throw new FastgenticError("Unsupported schedule response");
    return data;
  }

  async controlSchedule({id,revision,generation}:Pick<ScheduleStatus,"id"|"revision"|"generation">, control:ScheduleControl,signal?:AbortSignal){
    if (!validControl(id,revision,generation,control)) throw new FastgenticError("Invalid schedule action");
    const result=await this.postJson("schedules",{op:"control",id,revision,generation,control},signal);
    if(!record(result)||result.updated!==true) throw new FastgenticError("Schedule change unconfirmed");
  }

  async workScreen(
    queues: readonly string[],
    page: { history: boolean; task: string | null; page: number },
    submit?: { reference: string; text?: string },
    signal?: AbortSignal,
  ) {
    if (!queues.length || queues.length > 8 ||
        queues.some(q => !(queues.length === 1 && q === "@authorized") && !/^[a-zA-Z0-9_]{1,80}$/.test(q)) ||
        (submit && !/^[0-9a-f]{64}$/.test(submit.reference)))
      throw new FastgenticError("Invalid work request");
    const data = await this.postJson("workforce/review", {
      work: "screen", queues, history: page.history, task: page.task,
      page: page.page, submit,
    }, signal);
    if (!record(data) || !record(data.page) || !record(data.spec) ||
        !Array.isArray(data.actions) || data.actions.length > 32 ||
        typeof data.page.history !== "boolean" ||
        typeof data.page.page !== "number" || !Number.isSafeInteger(data.page.page) ||
        data.page.page < 0 || data.page.page > 1_000_000 ||
        !(data.page.task === null || (typeof data.page.task === "string" && data.page.task.length <= 256)))
      throw new FastgenticError("Invalid work screen");
    return { spec: data.spec, actions: data.actions, page: {
      history: data.page.history, task: data.page.task, page: data.page.page,
    }};
  }

  async listTasks(
    signal?: AbortSignal,
  ): Promise<Array<{ task: string; revision: number }>> {
    const result = await this.postJson(
      "workforce/review",
      { op: "list_tasks" },
      signal,
    );
    if (
      !record(result) ||
      !Array.isArray(result.tasks) ||
      result.tasks.length > 32
    )
      throw new FastgenticError("Invalid task list");
    return result.tasks.map((row: unknown) => {
      if (
        !record(row) ||
        typeof row.task !== "string" ||
        !executionId.test(row.task) ||
        typeof row.revision !== "number" ||
        !Number.isSafeInteger(row.revision) ||
        row.revision < 0
      )
        throw new FastgenticError("Invalid task row");
      return { task: row.task, revision: row.revision };
    });
  }
  async listContractReviews(signal?: AbortSignal) {
    return this.reviewInbox("list_contract_reviews", signal);
  }
  async listPeerReviews(signal?: AbortSignal) {
    return this.reviewInbox("list_peer_reviews", signal);
  }
  private async reviewInbox(
    op: "list_contract_reviews" | "list_peer_reviews",
    signal?: AbortSignal,
  ) {
    const value = await this.postJson("workforce/review", { op }, signal);
    if (
      !record(value) ||
      !Array.isArray(value.tasks) ||
      value.tasks.length > 32
    )
      throw new FastgenticError("Invalid peer inbox");
    return value.tasks.map((row: unknown) => {
      if (
        !record(row) ||
        typeof row.task !== "string" ||
        !executionId.test(row.task) ||
        typeof row.revision !== "number" ||
        !Number.isSafeInteger(row.revision) ||
        row.revision < 0 ||
        !(
          (op === "list_contract_reviews" && row.original === undefined) ||
          (typeof row.original === "string" &&
            /^[a-f0-9]{64}$/.test(row.original))
        )
      )
        throw new FastgenticError("Invalid peer review");
      if (
        row.submitted !== undefined &&
        (op !== "list_contract_reviews" ||
          typeof row.submitted !== "string" ||
          !/^[a-f0-9]{64}$/.test(row.submitted))
      )
        throw new FastgenticError("Invalid submitted document reference");
      return {
        task: row.task,
        revision: row.revision,
        original: row.original,
        ...(row.submitted === undefined ? {} : { submitted: row.submitted }),
      };
    });
  }
  async shareReference(
    execution: string,
    signal?: AbortSignal,
  ): Promise<string> {
    if (!executionId.test(execution))
      throw new FastgenticError("Invalid execution identifier");
    const value = await this.postJson("share-reference", { execution }, signal);
    if (
      !record(value) ||
      value.execution !== execution ||
      Object.keys(value).length !== 1
    )
      throw new FastgenticError("Invalid share reference");
    return execution;
  }
  async snapshot(execution: string, signal?: AbortSignal): Promise<Execution> {
    if (!executionId.test(execution))
      throw new FastgenticError("Invalid execution identifier");
    const result = await this.executionPost("snapshot", { execution }, signal);
    if (result.execution !== execution)
      throw new FastgenticError("Snapshot identity mismatch");
    return result;
  }
  async deliver(
    event: {
      execution: string;
      revision: number;
      subscription: string;
      event_id: string;
      payload: unknown;
    },
    signal?: AbortSignal,
  ): Promise<Execution> {
    if (
      !executionId.test(event.execution) ||
      !Number.isSafeInteger(event.revision) ||
      event.revision < 0 ||
      ![event.subscription, event.event_id].every((id) =>
        /^[A-Za-z0-9_-]{1,100}$/.test(id),
      ) ||
      event.payload === undefined
    )
      throw new FastgenticError("Invalid delivery reference");
    const result = await this.executionPost("deliver", event, signal);
    if (
      result.execution !== event.execution ||
      result.revision <= event.revision
    )
      throw new FastgenticError("Invalid event delivery receipt");
    return result;
  }
  async cancel(
    execution: string,
    revision: number,
    signal?: AbortSignal,
  ): Promise<Execution> {
    if (
      !executionId.test(execution) ||
      !Number.isSafeInteger(revision) ||
      revision < 0
    )
      throw new FastgenticError("Invalid cancellation");
    const result = await this.executionPost(
      "cancel",
      { execution, revision },
      signal,
    );
    if (
      result.execution !== execution ||
      result.status !== "cancelled" ||
      result.revision <= revision
    )
      throw new FastgenticError("Invalid cancellation response");
    return result;
  }
  private async executionPost(
    path: string,
    payload: unknown,
    signal?: AbortSignal,
    idempotencyKey?: string,
  ): Promise<Execution> {
    return executionResult(
      await this.postJson(path, payload, signal, idempotencyKey),
    );
  }

  async claimTask(
    task: string,
    revision: number,
    signal?: AbortSignal,
  ): Promise<number> {
    if (
      !executionId.test(task) ||
      !Number.isSafeInteger(revision) ||
      revision < 0
    )
      throw new FastgenticError("Invalid task or revision");
    const result = await this.postJson(
      "workforce/review",
      { task, revision },
      signal,
    );
    if (
      !record(result) ||
      result.task !== task ||
      result.revision !== revision + 1
    )
      throw new FastgenticError("Invalid claim receipt");
    return revision + 1;
  }

  async openReview(
    task: string,
    revision: number,
    original: string,
    signal?: AbortSignal,
  ): Promise<{ phase: string; findings: string | null }> {
    if (
      !executionId.test(task) ||
      !Number.isSafeInteger(revision) ||
      revision < 0 ||
      !/^[a-f0-9]{64}$/.test(original)
    )
      throw new FastgenticError("Invalid review reference");
    const value = await this.postJson(
      "workforce/review",
      { task, revision, original, action: { op: "open" } },
      signal,
    );
    if (
      !record(value) ||
      value.revision !== revision ||
      value.original !== original ||
      typeof value.phase !== "string" ||
      !(
        value.findings === null ||
        (typeof value.findings === "string" &&
          utf8ByteLength(value.findings) <= 2048)
      )
    )
      throw new FastgenticError("Invalid review response");
    return { phase: value.phase, findings: value.findings };
  }

  async saveReviewDraft(
    task: string,
    revision: number,
    original: string,
    findings: string,
    signal?: AbortSignal,
    requestId?: string,
    outstandingEnquiries?: readonly string[],
  ): Promise<number> {
    if (
      !executionId.test(task) ||
      !Number.isSafeInteger(revision) ||
      revision < 0 ||
      !/^[a-f0-9]{64}$/.test(original) ||
      !findings ||
      utf8ByteLength(findings) > 2048
    )
      throw new FastgenticError("Invalid review draft");
    if (requestId !== undefined && !/^[A-Za-z0-9_-]{1,128}$/.test(requestId))
      throw new FastgenticError("Invalid request ID");
    if (
      outstandingEnquiries !== undefined &&
      (!Array.isArray(outstandingEnquiries) ||
        outstandingEnquiries.length > 16 ||
        outstandingEnquiries.some(
          (q) =>
            typeof q !== "string" ||
            !q.trim() ||
            utf8ByteLength(q) > 512,
        ))
    )
      throw new FastgenticError("Invalid review enquiries");
    const result = await this.postJson(
      "workforce/review",
      {
        task,
        revision,
        original,
        request_id: requestId,
        action: {
          op: "draft",
          findings,
          outstanding_enquiries: outstandingEnquiries,
        },
      },
      signal,
    );
    if (
      !record(result) ||
      result.revision !== revision + 1 ||
      result.phase !== "claimed"
    )
      throw new FastgenticError("Invalid draft receipt");
    return revision + 1;
  }

  async downloadOriginal(
    task: string,
    revision: number,
    original: string,
    signal?: AbortSignal,
  ): Promise<Uint8Array> {
    if (
      !executionId.test(task) ||
      !Number.isSafeInteger(revision) ||
      revision < 0 ||
      !/^[a-f0-9]{64}$/.test(original)
    )
      throw new FastgenticError("Invalid document reference");
    const value = await this.postJson(
      "workforce/document",
      { task, revision, original },
      signal,
    );
    return this.verifiedDocument(value, original);
  }
  async readPeerReview(
    task: string,
    revision: number,
    original: string,
    signal?: AbortSignal,
  ) {
    const ref = { task, revision, original };
    const review = await this.postJson(
      "workforce/review",
      { ...ref, action: { op: "open" } },
      signal,
    );
    if (
      !record(review) ||
      review.phase !== "submitted" ||
      review.original !== original ||
      review.revision !== revision ||
      typeof review.reviewed !== "string" ||
      !/^[a-f0-9]{64}$/.test(review.reviewed) ||
      review.reviewed === original ||
      typeof review.findings !== "string" ||
      utf8ByteLength(review.findings) > 8192 ||
      (review.outstanding_enquiries !== undefined &&
        (!Array.isArray(review.outstanding_enquiries) ||
          review.outstanding_enquiries.length > 16 ||
          review.outstanding_enquiries.some(
            (q: unknown) =>
              typeof q !== "string" ||
              !q.trim() ||
              utf8ByteLength(q) > 512,
          ))) ||
      typeof review.reviewer !== "string" ||
      !review.reviewer
    )
      throw new FastgenticError("Invalid submitted review");
    const file = await this.postJson(
      "workforce/review",
      { ...ref, action: { op: "download_reviewed" } },
      signal,
    );
    return {
      reviewed: review.reviewed,
      findings: review.findings,
      reviewer: review.reviewer,
      enquiries: (review.outstanding_enquiries ?? []) as string[],
      bytes: await this.verifiedDocument(file, review.reviewed),
    };
  }
  async cancelClaimedReview(
    task: string,
    revision: number,
    original: string,
    signal?: AbortSignal,
  ) {
    const value = await this.postJson(
      "workforce/review",
      { task, revision, original, action: { op: "cancel_review" } },
      signal,
    );
    if (
      !record(value) ||
      value.phase !== "cancelled" ||
      value.revision !== revision + 1
    )
      throw new FastgenticError("Invalid cancelled review");
    return value.revision;
  }
  async reopenSubmittedReview(
    task: string,
    revision: number,
    original: string,
    reviewed: string,
    op: "withdraw_submission" | "request_revision",
    signal?: AbortSignal,
  ) {
    const value = await this.postJson(
      "workforce/review",
      { task, revision, original, action: { op, reviewed } },
      signal,
    );
    if (
      !record(value) ||
      value.phase !== "claimed" ||
      value.revision !== revision + 1 ||
      value.peer !== null ||
      value.reviewed !== reviewed
    )
      throw new FastgenticError("Invalid reopened review");
    return value.revision;
  }
  async approvePeerReview(
    task: string,
    revision: number,
    original: string,
    reviewed: string,
    signal?: AbortSignal,
  ) {
    const r = await this.postJson(
      "workforce/review",
      { task, revision, original, action: { op: "peer_approve", reviewed } },
      signal,
    );
    if (
      !record(r) ||
      r.phase !== "completed" ||
      r.revision !== revision + 1 ||
      r.reviewed !== reviewed ||
      typeof r.peer !== "string" ||
      typeof r.reviewer !== "string" ||
      !r.peer ||
      !r.reviewer ||
      r.peer === r.reviewer
    )
      throw new FastgenticError("Invalid countersignature");
    return r.revision;
  }
  private async verifiedDocument(value: unknown, original: string) {
    if (
      !record(value) ||
      value.digest !== original ||
      typeof value.base64 !== "string"
    )
      throw new FastgenticError("Invalid document response");
    const bytes = Uint8Array.from(atob(value.base64), (ch) => ch.charCodeAt(0));
    const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
    if (
      Array.from(hash, (b) => b.toString(16).padStart(2, "0")).join("") !==
      original
    )
      throw new FastgenticError("Document digest mismatch");
    return bytes;
  }

  async importReviewedDocument(
    task: string,
    bytes: Uint8Array,
    signal?: AbortSignal,
    evidence?: { revision: number; original: string },
  ): Promise<string> {
    if (
      evidence &&
      (!Number.isSafeInteger(evidence.revision) ||
        evidence.revision < 0 ||
        !/^[a-f0-9]{64}$/.test(evidence.original) ||
        bytes.length > 6000)
    )
      throw new FastgenticError("Invalid attested version");
    if (!executionId.test(task) || !bytes.length || bytes.length > 48000)
      throw new FastgenticError("Invalid reviewed document size or task");
    const value = await this.postJson(
      "workforce/import",
      { task, ...evidence, base64: btoa(String.fromCharCode(...bytes)) },
      signal,
    );
    const hash = new Uint8Array(
      await crypto.subtle.digest("SHA-256", new Uint8Array(bytes)),
    );
    const digest = Array.from(hash, (b) =>
      b.toString(16).padStart(2, "0"),
    ).join("");
    if (!record(value) || value.reviewed !== digest)
      throw new FastgenticError("Invalid document import receipt");
    return digest;
  }

  async submitReview(
    task: string,
    revision: number,
    original: string,
    reviewed: string,
    signal?: AbortSignal,
    requestId?: string,
  ): Promise<number> {
    if (
      !executionId.test(task) ||
      !Number.isSafeInteger(revision) ||
      revision < 0 ||
      ![original, reviewed].every((d) => /^[a-f0-9]{64}$/.test(d)) ||
      original === reviewed
    )
      throw new FastgenticError("Invalid reviewed document");
    if (requestId !== undefined && !/^[A-Za-z0-9_-]{1,128}$/.test(requestId))
      throw new FastgenticError("Invalid request ID");
    const result = await this.postJson(
      "workforce/review",
      {
        task,
        revision,
        original,
        request_id: requestId,
        action: { op: "submit", reviewed },
      },
      signal,
    );
    if (
      !record(result) ||
      result.phase !== "submitted" ||
      result.revision !== revision + 1 ||
      result.reviewed !== reviewed
    )
      throw new FastgenticError("Invalid review receipt");
    return revision + 1;
  }

  private async postJson(
    path: string,
    payload: unknown,
    signal?: AbortSignal,
    idempotencyKey?: string,
    maxBodyBytes = 65536,
  ): Promise<unknown> {
    const body = JSON.stringify(payload);
    if (body === undefined || utf8ByteLength(body) > maxBodyBytes)
      throw new FastgenticError("Input outside execution limits");
    const controller = new AbortController(),
      abort = () => controller.abort();
    const timeout = setTimeout(abort, 190000);
    signal?.addEventListener("abort", abort, { once: true });
    if (signal?.aborted) abort();
    try {
      const stopped = new Promise<never>((_, reject) => {
        if (controller.signal.aborted)
          reject(new FastgenticError("Disconnected"));
        else
          controller.signal.addEventListener(
            "abort",
            () => reject(new FastgenticError("Disconnected")),
            { once: true },
          );
      });
      const token = await Promise.race([this.token(), stopped]);
      if (!token || /[\r\n]/.test(token))
        throw new FastgenticError("Access token unavailable");
      const response = await (this.options.fetch ?? fetch)(
        new URL(path, this.endpoint),
        {
          method: "POST",
          redirect: "error",
          credentials: "omit",
          signal: controller.signal,
          headers: {
            Authorization: "Bearer " + token,
            "Content-Type": "application/json",
            Accept: "application/json",
            ...(idempotencyKey === undefined
              ? {}
              : { "Idempotency-Key": idempotencyKey }),
          },
          body,
        },
      );
      if (!response.ok)
        throw new FastgenticError(
          "Execution request rejected",
          response.status,
        );
      if (
        response.headers.get("content-type")?.split(";")[0] !==
          "application/json" ||
        !response.body
      )
        throw new FastgenticError("Expected JSON execution response");
      const reader = response.body.getReader();
      const decoder = new TextDecoder("utf-8", { fatal: true });
      let text = "",
        size = 0;
      try {
        while (true) {
          const { done, value } = await reader.read();
          if (done) break;
          size += value.byteLength;
          if (size > 262144)
            throw new FastgenticError("Execution response exceeds budget");
          text += decoder.decode(value, { stream: true });
        }
      } finally {
        reader.releaseLock();
      }
      return JSON.parse(text + decoder.decode());
    } finally {
      clearTimeout(timeout);
      signal?.removeEventListener("abort", abort);
      controller.abort();
    }
  }
  async *runAgent(
    input: AgentInput,
    signal?: AbortSignal,
  ): AsyncGenerator<AgentEvent> {
    for (const [value, limit] of [
      [input.threadId, 128],
      [input.runId, 128],
      [input.text, 512],
    ] as const)
      if (!value || utf8ByteLength(value) > limit)
        throw new FastgenticError("Input outside adapter limits");
    const controller = new AbortController();
    const abort = () => controller.abort();
    signal?.addEventListener("abort", abort, { once: true });
    if (signal?.aborted) abort();
    const timeout = setTimeout(abort, 120_000);
    let reader: ReadableStreamDefaultReader<Uint8Array> | undefined;
    try {
      const aborted = new Promise<never>((_, reject) => {
        if (controller.signal.aborted)
          reject(new FastgenticError("Disconnected"));
        else
          controller.signal.addEventListener(
            "abort",
            () => reject(new FastgenticError("Disconnected")),
            { once: true },
          );
      });
      const token = await Promise.race([this.token(), aborted]);
      if (!token || /[\r\n]/.test(token))
        throw new FastgenticError("Access token unavailable");
      const res = await (this.options.fetch ?? fetch)(
        new URL("agent", this.endpoint),
        {
          method: "POST",
          redirect: "error",
          credentials: "omit",
          signal: controller.signal,
          headers: {
            Authorization: "Bearer " + token,
            "Content-Type": "application/json",
            Accept: "text/event-stream",
          },
          body: JSON.stringify({
            threadId: input.threadId,
            runId: input.runId,
            messages: [{ id: input.runId, role: "user", content: input.text }],
            state: {},
            tools: [],
            context: [],
            forwardedProps: input.stateSnapshots
              ? { fastgenticStateSnapshots: true }
              : {},
          }),
        },
      );
      if (!res.ok) throw new FastgenticError("Request rejected", res.status);
      if (
        res.headers.get("content-type")?.split(";")[0] !==
          "text/event-stream" ||
        !res.body
      )
        throw new FastgenticError("Streaming transport unavailable");
      reader = res.body.getReader();
      const decoder = new TextDecoder("utf-8", { fatal: true });
      let buffer = "",
        received = 0,
        started = false,
        finished = false,
        stateReceived = false,
        message: string | undefined;
      while (!finished) {
        const part = await reader.read();
        if (part.done)
          throw new FastgenticError("Disconnected before a terminal event");
        received += part.value.byteLength;
        if (received > 262144)
          throw new FastgenticError("Event stream exceeds budget");
        buffer += decoder.decode(part.value, { stream: true });
        let split;
        while ((split = /\r?\n\r?\n/.exec(buffer))) {
          const block = buffer.slice(0, split.index);
          buffer = buffer.slice(split.index + split[0].length);
          const data = block
            .split(/\r?\n/)
            .filter((line) => line.startsWith("data:"))
            .map((line) => line.slice(5).replace(/^ /, ""))
            .join("\n");
          if (!data) continue;
          const event = parseEvent(data);
          if (event.type === "RUN_STARTED" || event.type === "RUN_FINISHED") {
            if (
              event.threadId !== input.threadId ||
              event.runId !== input.runId ||
              (event.type === "RUN_STARTED") === started ||
              message !== undefined
            )
              throw new FastgenticError("Unexpected run boundary");
            started = true;
            finished = event.type === "RUN_FINISHED";
          } else if (!started) throw new FastgenticError("Missing run start");
          else if (event.type === "RUN_ERROR") finished = true;
          else if (event.type === "STATE_SNAPSHOT") {
            if (!input.stateSnapshots || stateReceived || message !== undefined)
              throw new FastgenticError("Unexpected AG-UI state snapshot");
            stateReceived = true;
          } else if (event.type === "TEXT_MESSAGE_START") {
            if (message !== undefined || !event.messageId)
              throw new FastgenticError("Unexpected message start");
            message = event.messageId;
          } else if ("messageId" in event) {
            if (event.messageId !== message)
              throw new FastgenticError("Unexpected message identity");
            if (event.type === "TEXT_MESSAGE_END") message = undefined;
          }
          yield event;
          if (finished) break;
        }
      }
    } finally {
      clearTimeout(timeout);
      signal?.removeEventListener("abort", abort);
      if (reader) {
        try {
          await reader.cancel();
        } catch {
          // The transport may already have closed or aborted.
        } finally {
          reader.releaseLock();
        }
      }
      controller.abort();
    }
  }
}
export { ComponentCatalogue, type ComponentDefinition } from "./catalogue.js";
export { watchProjection } from "./projection.js";
export {
  inspectEffects,
  type EffectInspection,
  type InspectedEffect,
} from "./inspection.js";
export {
  ScenarioSession,
  parseScenario,
  type ScenarioManifest,
  type ScenarioAudit,
} from "./scenario.js";
export { verifyAuditCheckpoint } from "./audit.js";
