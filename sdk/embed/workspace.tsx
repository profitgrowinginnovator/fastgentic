import { RevisionReview, type ReviewBinding } from "./workspace-revision";
import { usePublication } from "./workspace-artifacts";
import { workspaceRead } from "./workspace-read";
import { useEffect, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import { FastgenticClient } from "@fastgentic/client";
import { FastgenticWebchat, type PresentationSource } from "@fastgentic/react";
import "@fastgentic/react/presentation.css";
import "@fastgentic/react/webchat.css";
import "./workspace.css";
import {
  DocumentPanel,
  type DocumentRevision,
  type DocumentRoute,
  type DocumentTask,
} from "./workspace-documents";

type Route = { application: string; capability: string };
type CaseTask = Route & {
  inputOutput: string;
  review?: ReviewBinding;
  label: string;
  summaryOutput?: string;
  messageInput?: string;
  replyOutput?: string;
  source?: Route;
};
type TaskOffer = CaseTask & {
  summary?: string;
  input: Record<string, string | number | boolean>;
};
type Workspace = {
  schedules?: boolean;
  workQueues?: string[];
  name: string;
  list: Route & { key: string; label: string; status: string };
  detail: Route & {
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
const caseTasks =
  workspace.detail.tasks ??
  (workspace.detail.task ? [workspace.detail.task] : []);
const legacyReview = workspace.documents?.document.review;
const documentTasks =
  workspace.documents?.document.tasks ??
  (legacyReview ? [{ ...legacyReview, label: "Open review task" }] : []);

type Row = { key: string; label: string; status: string };
type Thread = {
  id: string;
  title: string;
  alias: string;
  applicationDigest: string;
  pageCount?: number;
  availableTasks?: DocumentTask[];
  submissionRequest?: string;
  offers?: TaskOffer[];
  missingOffers?: boolean;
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

function clientFor(invitation: string) {
  let token: { value: string; expiry: number } | undefined;
  const getAccessToken = async () => {
    if (token && Date.now() < token.expiry) return token.value;
    const response = await fetch("/local-access-token", {
      method: "POST",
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
    token = {
      value: data.access_token,
      expiry: Date.now() + Math.max(0, data.expires_in - 3) * 1000,
    };
    return token.value;
  };
  return {
    client: new FastgenticClient({
      endpoint,
      allowLocalHttp: true,
      getAccessToken,
    }),
    getAccessToken,
  };
}

function Session({
  invitation,
  onExit,
}: {
  invitation: string;
  onExit: () => void;
}) {
  const { client, getAccessToken } = useMemo(
    () => clientFor(invitation),
    [invitation],
  );
  const [identity, setIdentity] = useState("");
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
        const actor = await client.identity(signal);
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
          if (layout === "single") {
            const title = record[workspace.entry.title];
            const [row] = records({ rows: [record], next: null }).rows;
            if (!row.key || !row.label || typeof title !== "string" || !title)
              throw Error("Invalid workspace entry");
            if (!signal.aborted) {
              setIdentity(actor);
              setSingleTitle(title);
              setSelected(row);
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
    })().catch(() => {
      if (!signal.aborted) setPageError("Could not load assigned matters.");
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
  const input = useMemo(() => {
    if (!selected) return undefined;
    if (caseTaskInput) return caseTaskInput;
    const binding = workspace.documents?.document;
    if (document && binding)
      return {
        [binding.parentInput]: selected.key,
        [binding.keyInput]: document.document_id,
        [binding.revisionInput]: document.revision,
      };
    return { [workspace.detail.input]: selected.key };
  }, [selected, document, caseTaskInput]);
  useEffect(() => {
    if (reviewing || !selected || !threadKey || !input || thread) return;
    const controller = new AbortController();
    const { signal } = controller;
    setMatterError("");
    void (async () => {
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
      if (!signal.aborted)
        setThreads((current) => ({
          ...current,
          [threadKey]: {
            id: result.execution,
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
            missingOffers,
            availableTasks:
              !taskOpen && document && fields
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
    selected,
    threadKey,
    input,
    thread,
    document,
    route,
    retry,
    taskOpen,
    reviewing,
    documentBinding,
    task,
    caseTask,
  ]);

  const publication = usePublication(
    client,
    document && !taskOpen ? documentBinding?.delivery : undefined,
    document && !taskOpen ? input : undefined,
    thread?.pageCount,
    document?.title,
  );

  function leaveCaseTask() {
    if (!caseTask) return;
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
        <h1>{singleTitle || workspace.name}</h1>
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
            void client.logout().catch(() => {});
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
          {workspace.documents &&
            !caseTask?.review &&
            selected &&
            threads[JSON.stringify([selected.key, undefined, undefined])] && (
              <DocumentPanel
                key={selected.key}
                client={client}
                route={workspace.documents}
                caseId={selected.key}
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
                  setTask(undefined);
                  leaveCaseTask();
                  setDocument(undefined);
                }}
              />
            )}
          {thread?.missingOffers && (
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
          {!document && (caseTask || !!thread?.offers?.length) && (
            <div className="live-documents live-task-actions">
              {caseTask ? (
                <>
                  {caseTask.summary && !caseTask.review && (
                    <strong>{caseTask.summary}</strong>
                  )}
                  <button type="button" onClick={leaveCaseTask}>
                    Back to case
                  </button>
                </>
              ) : (
                thread?.offers?.map((offer) => (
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
            (taskOpen || (thread?.availableTasks?.length ?? 0) > 0) && (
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
          {reviewing && caseTask?.review && selected ? (
            <RevisionReview
              key={threadKey}
              client={client}
              binding={caseTask.review}
              resource={selected.key}
              raw={caseTask.input[caseTask.review.subjectInput]}
              onReady={() => setConfirmed(caseTask)}
            />
          ) : thread && input ? (
            <FastgenticWebchat
              endpoint={endpoint}
              allowLocalHttp
              getAccessToken={getAccessToken}
              sessionKey={identity}
              schedules={workspace.schedules === true}
              workQueues={workspace.workQueues}
              thread={thread}
              layout="compact"
              encodeTurn={({ text }) =>
                caseTask?.messageInput
                  ? { ...input, [caseTask.messageInput]: text }
                  : input
              }
              readMessage={readText(caseTask?.messageInput)}
              readReply={readText(caseTask?.replyOutput)}
              presentationSources={taskOpen ? undefined : sources}
              actionsOnly={taskOpen && !caseTask?.messageInput}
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

function App() {
  const [invitation, setInvitation] = useState("");
  const [problem, setProblem] = useState("");
  if (invitation)
    return <Session invitation={invitation} onExit={() => setInvitation("")} />;
  return (
    <main className="live-sign-in">
      <h1>{workspace.name}</h1>
      <form
        onSubmit={async (event) => {
          event.preventDefault();
          const fields = new FormData(event.currentTarget);
          const file = fields.get("file");
          const code = String(fields.get("invitation") ?? "").trim();
          if (file instanceof File && file.name) {
            if (code) {
              setProblem("Use either an invitation file or a code.");
              return;
            }
            try {
              if (file.size > 66) throw Error();
              const value = (await file.text()).trim();
              if (!/^[a-f0-9]{64}$/i.test(value)) throw Error();
              setInvitation(value);
            } catch {
              setProblem("Choose a valid invitation file from your organiser.");
            }
          } else if (code) {
            setInvitation(code);
          } else {
            setProblem("Choose your invitation file or enter a code.");
          }
        }}
      >
        <label>
          Invitation file
          <input type="file" name="file" />
        </label>
        <details>
          <summary>Use an invitation code instead</summary>
          <label>
            Workspace invitation
            <input name="invitation" type="password" autoComplete="off" />
          </label>
        </details>
        {problem && <p role="alert">{problem}</p>}
        <button type="submit">Open workspace</button>
      </form>
    </main>
  );
}

createRoot(document.getElementById("root")!).render(<App />);
