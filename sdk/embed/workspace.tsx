import {SyntheticSession} from "./synthetic-session";
import type {Simulation} from "./synthetic-step";
import { receiveCallback, signIn, type LoginSession, type WorkspaceAccess } from "./workspace-auth";
import { revisionLabel, RevisionReview, type ReviewBinding } from "./workspace-revision";
import { usePublication } from "./workspace-artifacts";
import { workspaceRead } from "./workspace-read";
import { assignmentWait, recordProgress, type Progress } from "./workspace-wait";
import { AssignedInbox, type AssignmentDirectory } from "./workspace-assignments";
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { FastgenticClient, FastgenticError } from "@fastgentic/client";
import { updateSignedPresentation, RecordPagingContext, type RecordPage, FastgenticWebchat, FastgenticWorkInbox, FastgenticSignedPresentation, type PresentationSource, type RecordBadge, type ActionSectionOptions } from "@fastgentic/react";
import "@fastgentic/react/presentation.css";
import "@fastgentic/react/webchat.css";
import "./workspace.css";
import {
  DocumentPanel,
  caseDocumentOffers,
  documentInput,
  type DocumentPage,
  type DocumentRevision,
  type DocumentRoute,
  type DocumentTask,
} from "./workspace-documents";

type Route = { application: string; capability: string };
type CaseTask = Route & {
  inputOutput: string;
  rowId?: string;
  inlineActions?: boolean;
  restoreAssignment?: boolean;
  waitingLabel?: string;
  waitingSubscription?: string;
  badge?: RecordBadge;
  stages?: Record<string, { title: string; detail: string }>;
  review?: ReviewBinding;
  label: string;
  summaryOutput?: string;
  messageInput?: string;
  replyOutput?: string;
  source?: Route;
};
type TaskOffer = Omit<CaseTask, "inputOutput"> & {
  inputOutput?: string;
  summary?: string;
  input: Record<string, string | number | boolean>;
};
type Workspace = {
  simulation?: Simulation;
  schedules?: boolean;
  workQueues?: string[];
  inboxOnly?: boolean;
  assignedInbox?: AssignmentDirectory;
  name: string;
  list: Route & { key: string; label: string; status: string };
  detail: Route & {
    composer?: boolean;
    afterSummary?: ActionSectionOptions["spec"];
    recordPageSize?: number;
    input: string;
    submissionRequestOutput?: string;
    task?: CaseTask;
    tasks?: CaseTask[];
    timeline?: { source: string; output: string };
  };
  documents?: DocumentRoute;
  entry?: Route & { layout: string; title: string };
};

function readText(field?: string) {
  if (!field) return undefined;
  return (value: unknown) => {
    if (!value || typeof value !== "object" || !Object.hasOwn(value, field))
      return undefined;
    const result = (value as Record<string, unknown>)[field];
    return typeof result === "string" ? result : undefined;
  };
}

const bindings = document.getElementById("workspace-bindings")?.textContent;
if (!bindings) throw Error("Workspace bindings are missing");
const workspace: Workspace = JSON.parse(bindings);
const endpoint = window.location.origin;
const access: WorkspaceAccess = JSON.parse(document.getElementById("workspace-auth")!.textContent!);
const local = access.mode === "local" && ["127.0.0.1", "localhost", "[::1]"].includes(location.hostname);

function Brand() {
  const icon = document.querySelector<HTMLLinkElement>('link[rel="icon"]')!;
  return <div className="live-brand"><img alt="" src={icon.href} />Fastgentic</div>;
}
const caseTasks =
  workspace.detail.tasks ??
  (workspace.detail.task ? [workspace.detail.task] : []);
const legacyReview = workspace.documents?.document.review;
const documentTasks =
  workspace.documents?.document.tasks ??
  (legacyReview ? [{ ...legacyReview, label: "Open review task" }] : []);

type Row = { key: string; label: string; status: string };
type Thread = {
  revision: number;
  id: string;
  title: string;
  alias: string;
  applicationDigest: string;
  pageCount?: number;
  availableTasks?: DocumentTask[];
  submissionRequest?: string;
  offers?: TaskOffer[];
  missingOffers?: boolean;
  documentPage?: DocumentPage;
};

function records(values: unknown): { rows: Row[]; next: number | null } {
  const page = values as {
    rows?: Record<string, unknown>[];
    next?: number | null;
  };
  if (
    !Array.isArray(page?.rows) ||
    page.rows.length > 25 ||
    (page.next !== null &&
      (typeof page.next !== "number" ||
        !Number.isSafeInteger(page.next) ||
        page.next <= 0))
  )
    throw Error("Invalid matter page");
  return {
    next: page.next,
    rows: page.rows.map((record) => {
      const key = record?.[workspace.list.key];
      const label = record?.[workspace.list.label];
      const status = record?.[workspace.list.status];
      if (
        typeof key !== "string" ||
        typeof label !== "string" ||
        typeof status !== "string"
      )
        throw Error("Invalid matter record");
      return { key, label, status };
    }),
  };
}

function localToken(invitation: string) {
  let token: { value: string; expiry: number } | undefined;
  let pending: Promise<string> | undefined;
  async function refresh() {
    const response = await fetch("/local-access-token", {
      method: "POST",
      credentials: "omit",
      redirect: "error",
      headers: {
        "Content-Type": "application/json",
        Authorization: "Bearer " + invitation,
      },
      body: "{}",
      signal: AbortSignal.timeout(10000),
    });
    if (!response.ok) throw Error("Sign-in failed");
    const data = await response.json();
    if (
      typeof data.access_token !== "string" ||
      !Number.isFinite(data.expires_in)
    )
      throw Error("Invalid session response");
    if (data.renewal !== undefined) {
      if (typeof data.renewal !== "string" || !/^[a-f0-9]{64}$/.test(data.renewal))
        throw Error("Invalid workspace renewal");
      invitation = data.renewal;
    }
    token = {
      value: data.access_token,
      expiry: Date.now() + Math.max(0, data.expires_in - 3) * 1000,
    };
    return token.value;
  }
  return async () => {
    if (token && Date.now() < token.expiry) return token.value;
    pending ??= refresh().finally(() => { pending = undefined; });
    return pending;
  };
}

type RowView = Awaited<ReturnType<FastgenticClient["presentation"]>>;

// A row is a way into the existing task, never a source of permissions.
// Only a deliberate expansion starts work. Never replay an uncertain action.
function matchesTask(view: RowView, offer: TaskOffer) {
  const spec = updateSignedPresentation(view.spec, view.patches);
  const root = spec?.elements[spec.root];
  return root?.type === "Card" && root.props.title === offer.label;
}

type TaskState = NonNullable<Awaited<ReturnType<FastgenticClient["executionState"]>>["snapshot"]>;

function RowActions({ client, offer, getTask, dark, report, progress }: {
  report: (result: TaskState, view: RowView) => void;
  progress?: Progress;
  client: FastgenticClient;
  offer: TaskOffer;
  getTask: () => Promise<Thread>;
  dark: boolean;
}) {
  const [request] = useState(() => getTask);
  const [ready, setReady] = useState<{ task: Thread; view: RowView }>();
  const [notice, setNotice] = useState("");
  const [complete, setComplete] = useState(false);
  const [controller] = useState(() => new AbortController());
  const signal = controller.signal;
  useEffect(() => {
    void request().then(async (task) => {
      const view = await client.presentation(task.id, signal);
      if (view.applicationDigest !== task.applicationDigest || !matchesTask(view, offer)) throw Error();
      // A previous submission may have committed just before a disconnect.
      // Read the authoritative snapshot, never replay that submission.
      const state = await client.executionState(task.id, null, signal);
      if (!state.snapshot || state.applicationDigest !== task.applicationDigest ||
          state.snapshot.revision !== view.revision) throw Error();
      if (!signal.aborted) {
        report(state.snapshot, view);
        setReady({ task, view });
      }
    }).catch(() => {
      if (!signal.aborted) setNotice("Actions unavailable. Open the record to check its status.");
    });
    return () => controller.abort();
  }, [client, request, controller, signal]);
  if (notice) return <p className="fg-decision-receipt" role="status">
    {complete && <svg aria-hidden="true" width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.6">
      <circle cx="10" cy="10" r="8.5" /><path d="m6 10 3 3 5-6"/>
    </svg>}
    {notice}
  </p>;
  if (!ready) return <p role="status">Checking available actions…</p>;
  const { task, view } = ready;
  if (!view.actions.length) return <p role="status">{progress && progress.revision === view.revision
    ? progress.title : "No active actions. Open the record for details."}</p>;
  return <>
  {progress?.detail && progress.revision === view.revision && <section role="status" className="fg-task-stage">
    <strong>{progress.title}</strong><p>{progress.detail}</p>
  </section>}
  <FastgenticSignedPresentation controlsOnly theme={dark ? "dark" : "light"}
    spec={view.spec} patches={view.patches} actions={view.actions}
    onAction={async (reference, text) => {
      try {
        let result = await client.performPresentationAction(task.id, reference, signal, text);
        for (let step = 0; step < 8 && result.status === "runnable"; step++)
          result = await client.resume(task.id, signal, result.revision);
        if (signal.aborted) return;
        const next = await client.presentation(task.id, signal);
        if (signal.aborted) return;
        if (result.execution !== task.id || next.revision !== result.revision ||
            next.applicationDigest !== task.applicationDigest || !matchesTask(next, offer)) throw Error();
        report(result, next);
        if (result.status === "waiting" && next.actions.length) {
          setReady({ task, view: next });
          return;
        }
        if (result.status !== "completed") {
          setNotice(assignmentWait(offer, result) ?? "Open the record to check its current status.");
          return;
        }
        const message = readText(offer.replyOutput)?.(JSON.parse(result.output_json ?? "{}"));
        setComplete(true);
        setNotice(message ? "Complete · " + message : "Complete");
      } catch {
        if (!signal.aborted) setNotice("Decision could not be confirmed. Check the record before retrying.");
      }
    }}
  /></>;
}

function Session({
  session: login,
  onExit,
}: {
  session: LoginSession | ReturnType<typeof localToken>;
  onExit: () => void;
}) {
  const [key] = useState(() => crypto.randomUUID());
  const getAccessToken = useMemo(() =>
    typeof login === "function" ? login : login.getAccessToken,
    [login]);
  const client = useMemo(() =>
    new FastgenticClient({ endpoint, allowLocalHttp: local, getAccessToken }),
    [getAccessToken]);
  const [identity, setIdentity] = useState("");
  useEffect(() => {
    const original = window.document.title;
    if (local && identity) window.document.title = identity.replaceAll("_", " ") + " · " + workspace.name;
    return () => { window.document.title = original; };
  }, [identity]);
  const paging = useMemo(() => ({
    initialSize: workspace.detail.recordPageSize,
    positions: new Map<string, RecordPage>(),
  }), [identity]);
  const [singleTitle, setSingleTitle] = useState("");
  const [dark, setDark] = useState(false);
  const [queueOpen, setQueueOpen] = useState(false);
  const [page, setPage] = useState<{ rows: Row[]; next: number | null }>();
  const [digest, setDigest] = useState("");
  const [cursor, setCursor] = useState(0);
  const [previous, setPrevious] = useState<number[]>([]);
  const [selected, setSelected] = useState<Row>();
  const [document, setDocument] = useState<DocumentRevision>();
  const [task, setTask] = useState<DocumentTask>();
  const [actionCursors, setActionCursors] = useState<number[]>([]);
  const [actionOffset, setActionOffset] = useState(0);
  const actionCursor = actionCursors.at(-1) ?? 0;
  const [caseTask, setCaseTask] = useState<TaskOffer>();
  const [confirmed, setConfirmed] = useState<TaskOffer>();
  const reviewing = !!caseTask?.review && confirmed !== caseTask;
  const caseTaskInput = caseTask?.input;
  const taskOpen = task !== undefined || !!caseTask;
  const [threads, setThreads] = useState<Record<string, Thread>>({});
  const [pageError, setPageError] = useState("");
  const [matterError, setMatterError] = useState("");
  const [retry, setRetry] = useState(0);

  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    setPageError("");
    setPage(undefined);
    void (async () => {
      if (digest) {
        const result = await client.recordPage(
          { ...workspace.list, applicationDigest: digest },
          cursor,
          signal,
        );
        if (!signal.aborted) setPage(records(result));
      } else {
        // Native ingress verifies the bearer on each invocation and has no /whoami route.
        const actor = local ? await client.identity(signal) : "Organisation_account";
        if (local && workspace.assignedInbox?.actor === actor) {
          if (!signal.aborted) {
            setIdentity(actor);
            setSingleTitle(workspace.assignedInbox.title);
          }
          return;
        }
        if (workspace.inboxOnly && (!workspace.entry || !workspace.workQueues?.length))
          throw Error("Missing inbox configuration");
        if (workspace.entry) {
          const entry = await workspaceRead(
            client,
            {
              application: workspace.entry.application,
              capability: workspace.entry.capability,
              input: {},
            },
            signal,
          );
          if (entry.status !== "completed" || !entry.output_json)
            throw Error("Workspace unavailable");
          const record = JSON.parse(entry.output_json);
          const layout = record?.[workspace.entry.layout];
          if (workspace.inboxOnly && layout !== "single")
            throw Error("A work inbox requires a single workspace");
          if (layout === "single") {
            const title = record[workspace.entry.title];
            const [row] = records({ rows: [record], next: null }).rows;
            if (!row.key || !row.label || typeof title !== "string" || !title)
              throw Error("Invalid workspace entry");
            if (!signal.aborted) {
              setIdentity(actor);
              setSingleTitle(title);
              if (!workspace.inboxOnly) setSelected(row);
            }
            return;
          }
          if (layout !== "portfolio") throw Error("Unknown workspace layout");
        }
        const result = await workspaceRead(
          client,
          { ...workspace.list, input: { after: 0 } },
          signal,
        );
        if (result.status !== "completed" || !result.output_json)
          throw Error("Portfolio unavailable");
        const presentation = await client.presentation(
          result.execution,
          signal,
        );
        if (!signal.aborted) {
          setIdentity(actor);
          const first = records(JSON.parse(result.output_json));
          setPage(first);
          setSelected((current) => current ?? first.rows[0]);
          setDigest(presentation.applicationDigest);
        }
      }
    })().catch((error) => {
      if (signal.aborted) return;
      setQueueOpen(true);
      setPageError(error instanceof FastgenticError && [401, 403].includes(error.status ?? 0)
        ? "Access denied. Sign out and check your account."
        : "Could not load assigned matters.");
    });
    return () => controller.abort();
  }, [client, cursor, retry]);

  const documentBinding = workspace.documents?.document;
  const route =
    caseTask ??
    (document && documentBinding
      ? (task ?? documentBinding)
      : workspace.detail);
  const documentKey =
    selected &&
    document &&
    JSON.stringify([selected.key, document.document_id, document.revision]);
  const overviewKey =
    selected && JSON.stringify([selected.key, undefined, undefined]);
  const threadKey =
    selected &&
    (caseTask
      ? JSON.stringify([
          selected.key,
          caseTask.application,
          caseTask.capability,
          caseTaskInput,
        ])
      : task && documentKey
        ? JSON.stringify([documentKey, task.application, task.capability])
        : JSON.stringify([
            selected.key,
            document?.document_id,
            document?.revision,
          ]));
  const thread = threadKey ? threads[threadKey] : undefined;
  const reads = useRef(new Map<string, {
    idempotencyKey: string;
    execution?: string;
    pending?: Promise<Thread>;
  }>());
  const session = useMemo(() => new AbortController(), [client]);
  useEffect(() => () => session.abort(), [session]);
  const [progress, setProgress] = useState<Record<string, Progress>>({});
  useEffect(() => {
    // A cached thread must not outlive the progress and execution handles
    // it represents. Returning to a matter will re-read its assignments.
    reads.current.clear();
    setProgress({});
    if (caseTasks.some(task => task.restoreAssignment)) setThreads({});
  }, [overviewKey]);

  function updateProgress(key: string, offer: TaskOffer, state: TaskState, view: RowView) {
    if (reads.current.get(key)?.execution !== state.execution ||
        state.revision !== view.revision || !matchesTask(view, offer)) return;
    const complete = state.status === "completed";
    // Opening a delegated assignment again is a deliberate status check.
    // Keep the original execution and idempotency key, but do not cache
    // the waiting receipt after another actor can advance the execution.
    const waiting = !view.actions.length && assignmentWait(offer, state);
    if (offer.restoreAssignment && waiting) {
      const read = reads.current.get(key);
      if (read) read.pending = undefined;
    }
    const stage = state.status === "waiting"
      ? waiting
        ? { title: waiting, detail: undefined }
        : view.actions.map(a => offer.stages?.[a.id]).find(Boolean)
      : state.status === "runnable" && offer.waitingLabel
        ? { title: "Open actions to continue", detail: undefined } : undefined;
    const next = complete
      ? { title: readText(offer.replyOutput)?.(JSON.parse(state.output_json ?? "{}")) || "Complete", complete }
      : stage && { ...stage, complete };
    setProgress(current => recordProgress(current, key, state.revision, next));
  }

  // Details and inline controls share a single issuance. A deliberate retry
  // reuses the same key, even if the original receipt never reached the client.
  const loadRow = useCallback((key: string, offer: TaskOffer) => {
    let state = reads.current.get(key);
    if (!state) {
      state = { idempotencyKey: crypto.randomUUID() };
      reads.current.set(key, state);
    }
    const attempt = state;
    const { signal } = session;
    attempt.pending ??= (async () => {
      let result = await workspaceRead(client, {
        application: offer.application, capability: offer.capability,
        input: offer.input, idempotencyKey: attempt.idempotencyKey,
      }, signal);
      if (attempt.execution && attempt.execution !== result.execution) throw Error();
      attempt.execution = result.execution;
      for (let step = 0; step < 8 && result.status === "runnable"; step++) {
        result = await client.resume(result.execution, signal, result.revision);
        if (result.execution !== attempt.execution) throw Error();
      }
      if (result.status !== "waiting" && result.status !== "completed") throw Error();
      const view = await client.presentation(result.execution, signal);
      if (offer.inlineActions && !matchesTask(view, offer)) throw Error();
      return {
        id: result.execution, revision: result.revision, applicationDigest: view.applicationDigest,
        alias: offer.application + "." + offer.capability, title: offer.label,
      };
    })().catch(error => {
      attempt.pending = undefined;
      throw error;
    });
    return attempt.pending;
  }, [client, session]);
  const toolbarTasks = thread?.offers?.filter((offer) => !offer.rowId);
  const rowNavigation = new Map<string, { label: string; open: () => void; actions?: ReactNode; badge?: RecordBadge }>();
  if (!document && !taskOpen) {
    for (const offer of thread?.offers ?? []) {
      if (!offer.rowId || !selected) continue;
      const key = JSON.stringify([selected.key, offer.application, offer.capability, offer.input]);
      const getTask = () => loadRow(key, offer);
      rowNavigation.set(offer.rowId, {
        label: offer.label,
        badge: offer.badge && { ...offer.badge, progress: progress[key]?.title },
        open: () => setCaseTask(offer),
        actions: offer.inlineActions && !offer.review && !offer.messageInput
          ? progress[key]?.complete
            ? <p className="fg-decision-receipt" role="status">Complete · {progress[key].title}</p>
            : <RowActions client={client} offer={offer} getTask={getTask} dark={dark}
                progress={progress[key]} report={(state, view) => updateProgress(key, offer, state, view)} />
          : undefined,
      });
    }
  }
  const input = useMemo(() => {
    if (!selected) return undefined;
    if (caseTaskInput) return caseTaskInput;
    const binding = workspace.documents?.document;
    if (document && binding)
      return documentInput(binding, selected.key, document);
    return { [workspace.detail.input]: selected.key };
  }, [selected, document, caseTaskInput]);
  useEffect(() => {
    if (reviewing || !selected || !threadKey || !input || thread) return;
    const controller = new AbortController();
    const { signal } = controller;
    setMatterError("");
    void (async () => {
      if (caseTask?.rowId && caseTask.inlineActions) {
        const opened = await loadRow(threadKey, caseTask);
        if (!signal.aborted) setThreads(current => ({...current, [threadKey]: opened}));
        return;
      }
      let result = await workspaceRead(
        client,
        { application: route.application, capability: route.capability, input },
        signal,
      );
      if (taskOpen) {
        for (let step = 0; step < 8 && result.status === "runnable"; step++)
          result = await client.resume(
            result.execution,
            signal,
            result.revision,
          );
      }
      if (
        result.status !== "completed" &&
        (!taskOpen || result.status !== "waiting")
      )
        throw Error("Record unavailable");
      const presentation = await client.presentation(result.execution, signal);
      const fields = result.output_json
        ? JSON.parse(result.output_json)
        : undefined;
      const pageCountField =
        document && !taskOpen && documentBinding?.delivery?.pageCountOutput;
      const pageCount = pageCountField ? fields?.[pageCountField] : undefined;
      if (
        pageCountField &&
        (!Number.isSafeInteger(pageCount) || pageCount < 0 || pageCount > 24)
      )
        throw Error("Invalid document page count");
      const submissionOutput = workspace.detail.submissionRequestOutput;
      const submissionRequest =
        !document && submissionOutput ? fields?.[submissionOutput] : undefined;
      const currentStatus = fields?.[workspace.list.status];
      if (
        !signal.aborted &&
        !taskOpen &&
        !document &&
        typeof currentStatus === "string"
      ) {
        setPage(
          (current) =>
            current && {
              ...current,
              rows: current.rows.map((row) =>
                row.key === selected.key
                  ? { ...row, status: currentStatus }
                  : row,
              ),
            },
        );
      }
      const offers: TaskOffer[] = [];
      const availabilityByRoute = new Map<
        string,
        Record<string, unknown> | null
      >();
      let missingOffers = false;
      if (!taskOpen && !document)
        for (const binding of caseTasks) {
          let taskFields = fields;
          if (binding.source) {
            const sourceKey = JSON.stringify([
              binding.source.application,
              binding.source.capability,
            ]);
            if (!availabilityByRoute.has(sourceKey)) {
              try {
                const availability = await workspaceRead(
                  client,
                  {
                    ...binding.source,
                    input: { [workspace.detail.input]: selected.key },
                  },
                  signal,
                );
                if (
                  availability.status !== "completed" ||
                  !availability.output_json
                )
                  throw Error("Task availability unavailable");
                availabilityByRoute.set(
                  sourceKey,
                  JSON.parse(availability.output_json),
                );
              } catch {
                if (signal.aborted) return;
                availabilityByRoute.set(sourceKey, null);
              }
            }
            taskFields = availabilityByRoute.get(sourceKey);
            if (!taskFields) {
              missingOffers = true;
              continue;
            }
          }
          const raw = taskFields?.[binding.inputOutput];
          if (raw == null || raw === "") continue;
          if (typeof raw !== "string" || raw.length > 4096)
            throw Error("Invalid task");
          const payload = JSON.parse(raw);
          if (
            !payload ||
            Array.isArray(payload) ||
            typeof payload !== "object" ||
            payload[workspace.detail.input] !== selected.key ||
            (binding.messageInput !== undefined &&
              (binding.messageInput === workspace.detail.input ||
                typeof payload[binding.messageInput] !== "string")) ||
            !Object.entries(payload).every(
              ([key, value]) =>
                /^[a-z][a-z0-9_]{0,63}$/.test(key) &&
                (typeof value === "string" ||
                  typeof value === "boolean" ||
                  Number.isSafeInteger(value)),
            )
          )
            throw Error("Invalid task input");
          const summary = binding.summaryOutput
            ? taskFields?.[binding.summaryOutput]
            : undefined;
          if (
            binding.summaryOutput &&
            (typeof summary !== "string" ||
              !summary.trim() ||
              summary.length > 240)
          )
            throw Error("Invalid task summary");
          const review=binding.review;
          const received=review?.receivedOutput?taskFields?.[review.receivedOutput]:false;
          if(typeof received!=="boolean")throw Error("Invalid document status");
          offers.push({ ...binding, input: payload, summary, review:review&&received?{...review,upload:false}:review });
        }
      let documentPage: DocumentPage | undefined;
      if (!taskOpen && !document && workspace.documents?.document.taskPlacement === "case") {
        try {
          const result = await caseDocumentOffers(client, workspace.documents, selected.key, actionCursor, signal);
          if (signal.aborted) return;
          documentPage = result.page;
          offers.push(...result.offers);
          missingOffers ||= result.missing;
        } catch {
          if (signal.aborted) return;
          missingOffers = true;
        }
      }
      // Lookups are read-only. A list render must never start, advance, or
      // replay a business operation. Only a deliberate open invokes a task.
      for (const offer of offers) {
        if (!offer.restoreAssignment || !offer.rowId) continue;
        const saved = await client.lookupAssignment(offer, signal);
        if (signal.aborted) return;
        if (!saved) continue;
        const key = JSON.stringify([selected.key, offer.application, offer.capability, offer.input]);
        const view = await client.presentation(saved.execution, signal);
        if (signal.aborted) return;
        if (!matchesTask(view, offer) || saved.revision !== view.revision)
          throw Error("Assignment changed during restore");
        reads.current.set(key, { idempotencyKey: crypto.randomUUID(), execution: saved.execution });
        updateProgress(key, offer, saved, view);
      }
      if (!signal.aborted)
        setThreads((current) => ({
          ...current,
          [threadKey]: {
            id: result.execution,
            revision: result.revision,
            title: document
              ? `${document.title} · Revision ${document.revision}`
              : selected.label,
            alias: route.application + "." + route.capability,
            applicationDigest: presentation.applicationDigest,
            pageCount,
            submissionRequest:
              typeof submissionRequest === "string" && submissionRequest
                ? submissionRequest
                : undefined,
            offers,
            documentPage,
            missingOffers,
            availableTasks:
              !taskOpen && document && fields && documentBinding?.taskPlacement !== "case"
                ? documentTasks.filter(
                    ({ availableOutput }) => fields[availableOutput] === true,
                  )
                : undefined,
          },
        }));
    })().catch(() => {
      if (!signal.aborted)
        setMatterError(
          document
            ? "This document revision could not be opened."
            : "This matter could not be opened.",
        );
    });
    return () => controller.abort();
  }, [
    client,
    actionCursor,
    selected,
    threadKey,
    input,
    thread,
    document,
    route,
    retry,
    taskOpen,
    reviewing,
    loadRow,
    documentBinding,
    task,
    caseTask,
  ]);

  const invalidateOverview = useCallback((key: string | undefined) => {
    if (!key) return;
    setThreads(current => {
      if (!current[key]) return current;
      const next = { ...current };
      delete next[key];
      return next;
    });
  }, []);
  const refreshOverview = useCallback(
    () => invalidateOverview(overviewKey),
    [invalidateOverview, overviewKey],
  );
  const section = workspace.detail.afterSummary;
  // Keep each action section bounded, even when a revision offers several tasks.
  const offset = actionOffset < (toolbarTasks?.length ?? 0) ? actionOffset : 0;
  const nextCursor = thread?.documentPage?.next;
  const changeActionPage = (cursors: number[]) => {
    setActionCursors(cursors);
    setActionOffset(0);
    refreshOverview();
  };
  const afterSummary: ActionSectionOptions | undefined =
    section && thread && !taskOpen && (!document || thread.availableTasks?.length)
      ? {
          spec: section,
          revision: thread.revision,
          missing: thread.missingOffers,
          refresh: document ? undefined : refreshOverview,
          previous: document ? undefined : offset
            ? () => setActionOffset(offset - 12)
            : actionCursors.length ? () => changeActionPage(actionCursors.slice(0, -1)) : undefined,
          next: document ? undefined : (toolbarTasks?.length ?? 0) > offset + 12
            ? () => setActionOffset(offset + 12)
            : nextCursor ? () => changeActionPage([...actionCursors, nextCursor]) : undefined,
          offers: document
            ? (thread.availableTasks ?? []).map(item => ({
                label: item.label,
                open: () => setTask(item),
              }))
            : (toolbarTasks ?? []).slice(offset, offset + 12).map(item => ({
                label: item.label,
                title: item.review && selected
                  ? revisionLabel(item.input[item.review.subjectInput], selected.key)
                  : undefined,
                summary: item.summary,
                open: () => setCaseTask(item),
              })),
        }
      : undefined;

  const publication = usePublication(
    client,
    document && !taskOpen ? documentBinding?.delivery : undefined,
    document && !taskOpen ? input : undefined,
    thread?.pageCount,
    document?.title,
  );

  function leaveCaseTask() {
    if (!caseTask) return;
    if (caseTask.inlineActions) {
      setCaseTask(undefined);
      return;
    }
    if (threadKey) reads.current.delete(threadKey);
    setThreads((current) => {
      const next = { ...current };
      if (overviewKey) delete next[overviewKey];
      if (threadKey) delete next[threadKey];
      return next;
    });
    setConfirmed(undefined);
    setCaseTask(undefined);
  }

  function sources(
    _execution: string,
    _revision: number,
    output: string | null,
  ) {
    if (!output) return undefined;
    try {
      const record: unknown = JSON.parse(output);
      if (!record || typeof record !== "object") return undefined;
      const fields = record as Record<string, unknown>;
      if (document && workspace.documents) {
        const binding = workspace.documents.document;
        const text = fields[binding.textOutput];
        const preview = publication.preview;
        if (typeof text !== "string" && !binding.delivery) return undefined;
        return new Map<string, PresentationSource>([
          [
            binding.source,
            {
              kind: "DocumentViewer",
              data: {
                text:
                  preview?.text ??
                  (typeof text === "string"
                    ? text
                    : publication.failed
                      ? "The publication could not be loaded."
                      : thread?.pageCount
                        ? "Loading published pages…"
                        : "No published pages are available."),
                pages: preview?.pages,
                downloads: publication.downloads,
              },
            },
          ],
        ]);
      }
      const binding = workspace.detail.timeline;
      if (!binding || typeof fields[binding.output] !== "string")
        return undefined;
      const data = JSON.parse(fields[binding.output] as string);
      if (
        !data ||
        typeof data.current !== "string" ||
        !Array.isArray(data.milestones) ||
        !Array.isArray(data.exceptions)
      )
        return undefined;
      return new Map<string, PresentationSource>([
        [binding.source, { kind: "ProcessTimeline", data }],
      ]);
    } catch {
      return undefined;
    }
  }

  return (
    <div className="live-shell" data-theme={dark ? "dark" : "light"}>
      <header className="live-header">
        <Brand />
        <div className="live-section">{singleTitle && !rowNavigation.size && !caseTask ? singleTitle : workspace.name}</div>
        <span className="live-avatar" aria-hidden="true">{identity.split("_").map(part => part[0]).join("").slice(0,2)}</span>
        <span className="live-identity">{identity.replaceAll("_", " ")}</span>
        <button
          type="button"
          className="live-theme"
          aria-label={dark ? "Switch to light mode" : "Switch to dark mode"}
          title={dark ? "Switch to light mode" : "Switch to dark mode"}
          onClick={() => setDark(!dark)}
        >
          <svg
            aria-hidden="true"
            width="19"
            height="19"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.7"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            {dark ? (
              <>
                <circle cx="12" cy="12" r="4" />
                <path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.4 1.4m11.2 11.2L19 19m0-14-1.4 1.4M6.4 17.6 5 19" />
              </>
            ) : (
              <path d="M20.9 13.3A9 9 0 0 1 10.7 3.1a9 9 0 1 0 10.2 10.2Z" />
            )}
          </svg>
        </button>
        <button
          onClick={() => {
            if (local) void client.logout().catch(() => {});
            onExit();
          }}
        >
          Sign out
        </button>
      </header>
      <main className="live-workspace" data-single={Boolean(singleTitle)}>
        {!singleTitle && (
          <>
            <button
              className="live-queue-toggle"
              type="button"
              aria-expanded={queueOpen}
              aria-controls="live-queue"
              onClick={() => setQueueOpen(!queueOpen)}
            >
              {queueOpen ? "Hide matters" : "Browse matters"}
            </button>
            <aside
              id="live-queue"
              className="live-queue"
              data-open={queueOpen}
              aria-label="Assigned matters"
            >
              <header>
                <h2>My matters</h2>
              </header>
              {pageError ? (
                <p role="alert">
                  {pageError}{" "}
                  <button onClick={() => setRetry((value) => value + 1)}>
                    Retry
                  </button>
                </p>
              ) : !page ? (
                <p role="status">Loading matters…</p>
              ) : !page.rows.length ? (
                <p>No assigned matters.</p>
              ) : (
                <ul>
                  {page.rows.map((row) => (
                    <li key={row.key}>
                      <button
                        type="button"
                        aria-current={
                          selected?.key === row.key ? "page" : undefined
                        }
                        onClick={() => {
                          setTask(undefined);
                          leaveCaseTask();
                          setDocument(undefined);
                          if (section)
                            invalidateOverview(JSON.stringify([row.key, undefined, undefined]));
                          setActionOffset(0);
                          setActionCursors([]);
                          setSelected(row);
                          setQueueOpen(false);
                        }}
                      >
                        <strong>{row.label}</strong>
                        <small>{row.key}</small>
                        <span className="live-stage">{row.status}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
              <nav aria-label="Matter pages">
                <button
                  disabled={!previous.length || !page}
                  onClick={() => {
                    setCursor(previous.at(-1) ?? 0);
                    setPrevious(previous.slice(0, -1));
                  }}
                >
                  Previous
                </button>
                {page && (
                  <span aria-live="polite">Page {previous.length + 1}</span>
                )}
                <button
                  disabled={!page?.next}
                  onClick={() => {
                    if (page?.next) {
                      setPrevious([...previous, cursor]);
                      setCursor(page.next);
                    }
                  }}
                >
                  Next
                </button>
              </nav>
            </aside>
          </>
        )}
        <div className="live-case">
          {local && identity && workspace.simulation && <SyntheticSession actor={identity} client={client} plan={workspace.simulation} detail={workspace.detail} dark={dark} />}
          {workspace.documents &&
            !caseTask?.review &&
            !(caseTask && !caseTask.inputOutput) &&
            selected &&
            threads[JSON.stringify([selected.key, undefined, undefined])] && (
              <DocumentPanel
                key={selected.key}
                client={client}
                route={workspace.documents}
                caseId={selected.key}
                initialPage={!actionCursor && overviewKey ? threads[overviewKey]?.documentPage : undefined}
                selected={document}
                onOpen={(revision) => {
                  const key = JSON.stringify([
                    selected.key,
                    revision.document_id,
                    revision.revision,
                  ]);
                  setThreads((existing) => {
                    const remaining = { ...existing };
                    delete remaining[key];
                    return remaining;
                  });
                  setTask(undefined);
                  leaveCaseTask();
                  setDocument(revision);
                }}
                onOverview={() => {
                  if (section) refreshOverview();
                  setTask(undefined);
                  leaveCaseTask();
                  setDocument(undefined);
                }}
              />
            )}
          {thread?.missingOffers && !afterSummary && (
            <div className="live-documents live-task-actions" role="status">
              Some tasks could not be checked.
              <button
                type="button"
                onClick={() =>
                  setThreads((current) => {
                    const next = { ...current };
                    if (overviewKey) delete next[overviewKey];
                    return next;
                  })
                }
              >
                Retry
              </button>
            </div>
          )}
          {!document && (caseTask || (!afterSummary && !!toolbarTasks?.length)) && (
            <div className="live-documents live-task-actions">
              {caseTask ? (
                <>
                  {caseTask.summary && !caseTask.review && (
                    <strong>{caseTask.summary}</strong>
                  )}
                  <button type="button" aria-label={caseTask.rowId ? "Back to list" : "Back to case"} autoFocus={!!caseTask.rowId} onClick={leaveCaseTask}>
                    {caseTask.rowId ? "Back to list" : "Back to case"}
                  </button>
                </>
              ) : (
                toolbarTasks?.map((offer) => (
                  <button
                    key={offer.inputOutput}
                    type="button"
                    onClick={() => setCaseTask(offer)}
                  >
                    {offer.label}
                  </button>
                ))
              )}
            </div>
          )}
          {document &&
            (taskOpen || (!afterSummary && (thread?.availableTasks?.length ?? 0) > 0)) && (
              <div className="live-documents live-task-actions">
                {taskOpen ? (
                  <button
                    type="button"
                    onClick={() => {
                      if (documentKey)
                        setThreads((current) => {
                          const next = { ...current };
                          delete next[documentKey];
                          if (threadKey) delete next[threadKey];
                          return next;
                        });
                      setTask(undefined);
                      leaveCaseTask();
                    }}
                  >
                    Back to document
                  </button>
                ) : (
                  thread?.availableTasks?.map((available) => (
                    <button
                      key={available.capability}
                      type="button"
                      onClick={() => setTask(available)}
                    >
                      {available.label}
                    </button>
                  ))
                )}
              </div>
            )}
          {document && publication.failed && (
            <p className="live-empty" role="status">
              Could not load rendered pages.{" "}
              <button type="button" onClick={publication.retry}>
                Retry
              </button>
            </p>
          )}
          {local && workspace.assignedInbox?.actor === identity ? (
            <AssignedInbox directory={workspace.assignedInbox} client={client} theme={dark ? "dark" : "light"} />
          ) : workspace.inboxOnly && workspace.workQueues && singleTitle ? (
            <FastgenticWorkInbox client={client} queues={workspace.workQueues} theme={dark ? "dark" : "light"} />
          ) : reviewing && caseTask?.review && selected ? (
            <RevisionReview
              key={threadKey}
              client={client}
              binding={caseTask.review}
              resource={selected.key}
              raw={caseTask.input[caseTask.review.subjectInput]}
              onReady={() => setConfirmed(caseTask)}
            />
          ) : thread && input ? (
            <RecordPagingContext.Provider value={paging}>
            <FastgenticWebchat
              endpoint={endpoint}
              allowLocalHttp={local}
              getAccessToken={getAccessToken}
              sessionKey={key}
              schedules={workspace.schedules === true}
              workQueues={workspace.simulation ? undefined : workspace.workQueues}
              thread={thread}
              rowNavigation={rowNavigation}
              onTaskState={caseTask?.inlineActions && threadKey
                ? (state, view) => updateProgress(threadKey, caseTask, state, view) : undefined}
              taskStage={threadKey && progress[threadKey]?.detail
                ? {title: progress[threadKey].title, detail: progress[threadKey].detail!, revision: progress[threadKey].revision} : undefined}
              afterSummary={afterSummary}
              layout="compact"
              encodeTurn={({ text }) =>
                caseTask?.messageInput
                  ? { ...input, [caseTask.messageInput]: text }
                  : input
              }
              readMessage={readText(caseTask?.messageInput)}
              readReply={readText(caseTask?.replyOutput)}
              presentationSources={taskOpen ? undefined : sources}
              actionsOnly={taskOpen ? !caseTask?.messageInput : !document && workspace.detail.composer === false}
              advanceAfterAction={taskOpen}
              advanceAfterTurn={!!caseTask?.messageInput}
              documentSubmission={
                !taskOpen && thread.submissionRequest && selected
                  ? {
                      caseId: selected.key,
                      requestId: thread.submissionRequest,
                    }
                  : undefined
              }
              theme={dark ? "dark" : "light"}
            />
            </RecordPagingContext.Provider>
          ) : (
            <section className="live-empty">
              {matterError ? (
                <p role="alert">
                  {matterError}{" "}
                  <button onClick={() => setRetry((value) => value + 1)}>
                    Retry
                  </button>
                </p>
              ) : (
                <p role="status">
                  {selected
                    ? "Opening matter…"
                    : "Select a matter to open its case conversation."}
                </p>
              )}
            </section>
          )}
        </div>
      </main>
    </div>
  );
}

// Clear the single-use fragment before the first React render. The invitation
// itself never leaves the local launcher during automatic opening.
function consumeLaunch() {
  if (!local || !location.hash.startsWith("#fastgentic-launch=")) return;
  const key = location.hash.slice("#fastgentic-launch=".length);
  history.replaceState(null, "", location.pathname + location.search);
  if (!/^[a-f0-9]{64}$/.test(key)) return;
  const token = localToken(key);
  return token().then(() => token, () => undefined);
}
let startup = consumeLaunch();

function App() {
  const [session, setSession] = useState<LoginSession | ReturnType<typeof localToken>>();
  const [busy, setBusy] = useState(Boolean(startup));
  const [problem, setProblem] = useState("");
  useEffect(() => {
    if (!startup) return;
    let active = true;
    void startup.then(token => {
      if (!active) return;
      startup = undefined;
      if (token) setSession(() => token);
      else setProblem("This launch link expired. Enter the invite code from your terminal.");
      setBusy(false);
    });
    return () => { active = false; };
  }, []);
  if (session) return <Session session={session} onExit={async () => {
    setSession(undefined);
    setProblem("");
    if (typeof session === "function") return;
    setBusy(true);
    const ok = await session.logout().catch(() => false);
    setProblem(ok
      ? "Signed out of Fastgentic. On shared devices, also sign out of your identity provider."
      : "Signed out locally. Provider revocation could not be confirmed. Sign out with your provider.");
    setBusy(false);
  }} />;
  if (access.mode === "oidc") return (
    <main className="live-sign-in">
      <Brand />
      <h1>{workspace.name}</h1>
      <p>Use your organisation’s sign-in method to open this workspace.</p>
      <button type="button" disabled={busy} onClick={async () => {
        setBusy(true);
        setProblem("");
        try {
          setSession(await signIn(access));
        } catch {
          setProblem("Sign-in did not finish. Allow the sign-in window and try again.");
        } finally {
          setBusy(false);
        }
      }}>{busy ? "Please wait…" : "Continue with SSO"}</button>
      {problem && <p role="status">{problem}</p>}
    </main>
  );
  if (!local) return <main className="live-sign-in"><Brand />
    <p role="alert">Sign-in is unavailable. Contact your workspace administrator.</p>
  </main>;
  return (
    <main className="live-sign-in">
      <Brand />
      <h1>{workspace.name}</h1>
      <p id="invite-help">Paste the invite code from your terminal to open this local workspace.</p>
      <form
        onSubmit={async (event) => {
          event.preventDefault();
          if (busy) return;
          const form = event.currentTarget;
          const code = String(new FormData(form).get("invitation") ?? "").trim();
          if (!/^[a-f0-9]{64}$/i.test(code)) {
            setProblem("Paste the full invite code from your terminal.");
            return;
          }
          setBusy(true);
          setProblem("");
          try {
            const getToken = localToken(code);
            await getToken();
            form.reset();
            setSession(() => getToken);
          } catch {
            setProblem("Couldn’t sign in. Check the code and that your demo is running.");
          } finally {
            setBusy(false);
          }
        }}
      >
        <label>
          Invite code
          <input
            name="invitation"
            type="password"
            autoComplete="off"
            spellCheck={false}
            placeholder="Paste invite code"
            readOnly={busy}
            aria-invalid={!!problem}
            aria-describedby={problem ? "invite-error" : "invite-help"}
            onChange={() => setProblem("")}
          />
        </label>
        {problem && <p id="invite-error" role="alert">{problem}</p>}
        <button type="submit" disabled={busy}>{busy ? "Signing in…" : "Open workspace"}</button>
      </form>
    </main>
  );
}

if (access.mode === "oidc" && receiveCallback()) {
  document.getElementById("root")!.textContent = "Return to the workspace to finish signing in.";
} else {
  createRoot(document.getElementById("root")!).render(<App />);
}
