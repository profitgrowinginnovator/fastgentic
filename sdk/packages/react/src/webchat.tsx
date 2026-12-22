import {ActionSection, type ActionSectionOptions} from "./action-section.js";
import {FastgenticSchedules} from "./schedules.js";
import { FastgenticWorkInbox } from "./work-inbox.js";
import { useEffect, useMemo, useRef, useState } from "react";
import { FastgenticClient, FastgenticError, type ClientOptions, type Execution } from "@fastgentic/client";
import type { PresentationSource } from "./presentation-sources.js";
import { FastgenticSignedPresentation, updateSignedPresentation } from "./presentation.js";

type Message = { text: string; attachment?: { reference: string; name: string } };
type Page = Awaited<ReturnType<FastgenticClient["conversation"]>>;
type Presentation = Awaited<ReturnType<FastgenticClient["presentation"]>>;

export type FastgenticWebchatProps = Pick<ClientOptions, "endpoint" | "getAccessToken" | "allowLocalHttp" | "fetch"> & {
  /** Change when the principal or effective authority changes. */
  sessionKey: string;
  schedules?: boolean;
  workQueues?: readonly string[];
  thread: { id: string; title: string; alias: string; applicationDigest: string };
  encodeTurn: (message: Message) => unknown;
  /** Observe the structured task without fetching messages or composing turns. */
  actionsOnly?: boolean;
  /** Read-only workspace offers. Opening a task still requires an explicit choice. */
  afterSummary?: ActionSectionOptions;
  /** Bounded task offers from the active workspace read, never from a historical message. */
  rowNavigation?: import("./table.js").RecordRowNavigation;
  /** Only report the current, revision-matched execution and its issued actions. */
  onTaskState?: (state: Execution, view: Presentation) => void;
  taskStage?: { title: string; detail: string; revision: number };
  readMessage?: (input: unknown) => string | undefined;
  readReply?: (output: unknown) => string | undefined;
  /** Resolve authorized data slots for the current execution and revision. */
  advanceAfterAction?: boolean;
  /** Drive bounded, revision-checked steps after the gateway accepts a turn. */
  advanceAfterTurn?: boolean;
  presentationSources?: (execution: string, revision: number, outputJson: string | null) => ReadonlyMap<string, PresentationSource> | undefined;
  documentSubmission?: { caseId: string; requestId: string };
  attachment?: (file: File, signal: AbortSignal) => Promise<{ reference: string; name: string }>;
  theme?: "light" | "dark" | "system";
  accent?: "indigo" | "teal";
  layout?: "full" | "compact";
};

const terminal = (status: Execution["status"]) => ["completed", "cancelled", "failed"].includes(status);
const statusLabels: Record<Execution["status"], string> = {
  runnable: "Queued", running: "Working", waiting: "Waiting for input",
  completed: "Complete", cancelled: "Cancelled", failed: "Failed",
};

function textMessage(raw: string | null, decode?: FastgenticWebchatProps["readMessage"]) {
  if (raw === null) return undefined;
  try {
    const value: unknown = JSON.parse(raw);
    const text = decode ? decode(value) : typeof value === "string" ? value : undefined;
    return typeof text === "string" ? text.slice(0, 4096) : undefined;
  } catch {
    return undefined;
  }
}

export function FastgenticWebchat(props: FastgenticWebchatProps) {
  return <WebchatSession key={JSON.stringify([props.endpoint, props.sessionKey, props.thread.id,
    props.thread.alias, props.thread.applicationDigest, props.actionsOnly, props.documentSubmission?.caseId, props.documentSubmission?.requestId])} {...props} />;
}

function WebchatSession({
  endpoint, getAccessToken, allowLocalHttp, fetch, thread, encodeTurn, readMessage, readReply, attachment, presentationSources, advanceAfterAction, advanceAfterTurn, documentSubmission,
  schedules, workQueues, rowNavigation, onTaskState, taskStage, afterSummary, actionsOnly = false, layout = "full", theme = "system", accent = "indigo",
}: FastgenticWebchatProps) {
  const token = useRef(getAccessToken);
  token.current = getAccessToken;
  const client = useMemo(() => new FastgenticClient({
    endpoint, allowLocalHttp, fetch, getAccessToken: () => token.current(),
  }), [endpoint, allowLocalHttp, fetch]);
  const [lifetime, setLifetime] = useState<AbortController | null>(null);
  const [history, setHistory] = useState<{ after: string | null; page: Page }>();
  const [earlier, setEarlier] = useState<{
    page: Page; selected: string;
    turns: { execution: string; input?: string; output?: string }[];
  }>();
  const [after, setAfter] = useState<string | null>(null);
  const page = history?.after === after ? history.page : undefined;
  const [previous, setPrevious] = useState<(string | null)[]>([]);
  const [selected, setSelected] = useState(thread.id);
  const request = selected === thread.id ? documentSubmission : undefined;
  const submission = afterSummary?.spec.upload ? undefined : request;
  const [draft, setDraft] = useState("");
  const [attached, setAttached] = useState<Message["attachment"]>();
  const [submissionFile, setSubmissionFile] = useState<File>();
  const [submissionError, setSubmissionError] = useState("");
  const [submittedName, setSubmittedName] = useState("");
  const [uploading, setUploading] = useState(false);
  const [sending, setSending] = useState(false);
  const [pending, setPending] = useState<{ key: string; input: unknown; message: Message }>();
  const [localInputs, setLocalInputs] = useState<Record<string, Message>>({});
  const [readVersion, setReadVersion] = useState(0);
  const [pageError, setPageError] = useState(false);
  const [messageError, setMessageError] = useState("");
  const [historyOpen, setHistoryOpen] = useState(false);
  const [detailsOpen, setDetailsOpen] = useState(false);
  const fileInput = useRef<HTMLInputElement>(null);
  const activeCommand = useRef(false);
  const refresh = () => setReadVersion(value => value + 1);
  const [view, setView] = useState<{
    execution: string;
    state?: Execution;
    presentation?: Presentation;
    input?: string;
    error?: boolean;
  }>({ execution: thread.id });

  useEffect(() => {
    const controller = new AbortController();
    setLifetime(controller);
    return () => controller.abort();
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    setPageError(false);
    void client.conversation(thread.id, after, controller.signal).then(result => {
      if (result.applicationDigest !== thread.applicationDigest) throw new Error("Conversation version mismatch");
      if (!controller.signal.aborted) setHistory({ after, page: result });
    }).catch(() => {
      if (!controller.signal.aborted) {
        setHistory(undefined);
        setPageError(true);
      }
    });
    return () => controller.abort();
  }, [client, thread.id, thread.applicationDigest, after, readVersion]);

  useEffect(() => {
    const controller = new AbortController();
    const update = (value: Partial<typeof view>) => {
      if (!controller.signal.aborted) setView(previous => {
        if (previous.execution !== selected) return { execution: selected, ...value };
        if (value.state && previous.state && value.state.revision < previous.state.revision) return previous;
        return { ...previous, ...value };
      });
    };
    setView(previous => previous.execution === selected ? previous : { execution: selected });
    if (!actionsOnly) void client.conversationMessage(thread.id, selected + ":input", controller.signal)
      .then(raw => update({ input: textMessage(raw, readMessage) }))
      .catch(() => {});
    void (async () => {
      try {
        for await (const frame of client.observeExecution(selected, { signal: controller.signal, transport: "stream" })) {
          if (frame.applicationDigest !== thread.applicationDigest) throw new Error("Execution version mismatch");
          if (frame.snapshot) update({
            state: frame.snapshot, presentation: frame.presentation ?? undefined, error: false,
          });
        }
      } catch {
        update({ error: true });
      }
    })();
    return () => controller.abort();
  }, [client, thread.id, thread.applicationDigest, selected, readMessage, readVersion, actionsOnly]);

  useEffect(() => {
    if (actionsOnly || !page) return;
    const index = page.turns.findIndex(turn => turn.execution === selected);
    if (index < 1) return;
    const controller = new AbortController();
    void (async () => {
      const turns = [];
      try {
        for (const turn of page.turns.slice(Math.max(0, index - 6), index)) {
          const input = textMessage(
            await client.conversationMessage(thread.id, turn.inputReference, controller.signal), readMessage);
          const output = typeof turn.outputReference === "string" ? textMessage(
            await client.conversationMessage(thread.id, turn.outputReference, controller.signal), readReply) : undefined;
          turns.push({ execution: turn.execution, input, output });
        }
        if (!controller.signal.aborted) setEarlier({ page, selected, turns });
      } catch {
        if (!controller.signal.aborted) setEarlier(undefined);
      }
    })();
    return () => controller.abort();
  }, [client, page, selected, thread.id, readMessage, readReply, actionsOnly]);

  async function send() {
    if (!lifetime || lifetime.signal.aborted || activeCommand.current || uploading ||
        (!pending && !draft.trim() && !attached)) return;
    activeCommand.current = true;
    setSending(true);
    setMessageError("");
    let attempted = false;
    try {
      const message = { text: draft.trim(), ...(attached ? { attachment: attached } : {}) };
      const command = pending ?? {
        key: crypto.randomUUID(),
        input: JSON.parse(JSON.stringify(encodeTurn(message))),
        message,
      };
      setPending(command);
      attempted = true;
      const result = await client.submitTurn(thread.id, thread.alias, command.key, command.input, lifetime.signal);
      if (lifetime.signal.aborted) return;
      setLocalInputs(previous => Object.fromEntries(
        [...Object.entries(previous), [result.execution, command.message]].slice(-32),
      ));
      setDraft("");
      setAttached(undefined);
      setPending(undefined);
      setSelected(result.execution);
      setAfter(null);
      setPrevious([]);
      refresh();
      if (advanceAfterTurn) {
        let current = result;
        try {
          for (let step = 0; step < 8 && current.status === "runnable"; step++)
            current = await client.resume(current.execution, lifetime.signal, current.revision);
        } catch {
          // The message is already accepted. Never offer to submit it again.
          if (!lifetime.signal.aborted)
            setMessageError("Message received. Check the conversation before resuming.");
        } finally {
          if (!lifetime.signal.aborted) refresh();
        }
      }
    } catch (error) {
      if (!lifetime.signal.aborted) {
        const rejected = !attempted || (!pending && error instanceof FastgenticError &&
          [400, 401, 403, 404].includes(error.status ?? 0));
        if (rejected) setPending(undefined);
        setMessageError(rejected ? "Message was rejected. Check the draft and try again."
          : "Message could not be confirmed. Retry uses the same request.");
      }
    } finally {
      activeCommand.current = false;
      if (!lifetime.signal.aborted) setSending(false);
    }
  }

  async function attach(file: File) {
    if (!attachment || !lifetime || lifetime.signal.aborted || uploading || pending || sending) return;
    setUploading(true);
    setMessageError("");
    try {
      const item = await attachment(file, lifetime.signal);
      if (!item.reference || item.reference.length > 256 || !item.name || item.name.length > 256)
        throw new Error("Invalid attachment reference");
      if (!lifetime.signal.aborted) setAttached(item);
    } catch {
      if (!lifetime.signal.aborted) setMessageError("Attachment could not be added.");
    } finally {
      if (!lifetime.signal.aborted) setUploading(false);
    }
  }

  async function submitDocument() {
    if (!request || submittedName || submissionError || !submissionFile || !lifetime || lifetime.signal.aborted || activeCommand.current) return;
    setSubmissionError("");
    activeCommand.current = true;
    setUploading(true);
    setMessageError("");
    try {
      await client.submitArtifact(request, submissionFile, lifetime.signal);
      if (!lifetime.signal.aborted) {
        setSubmittedName(submissionFile.name);
        setSubmissionFile(undefined);
      }
    } catch {
      if (!lifetime.signal.aborted) {
        if (afterSummary?.spec.upload) {
          // The server might already have accepted the file. A new read must
          // confirm that the request is still open before another submission.
          setSubmissionFile(undefined);
          setSubmissionError("Submission could not be confirmed. Refresh to check whether the document is still requested.");
        } else setMessageError("The document could not be submitted. Check the file and try again.");
      }
    } finally {
      activeCommand.current = false;
      if (!lifetime.signal.aborted) setUploading(false);
    }
  }

  const disconnected = view.execution === selected && view.error;
  const current = view.execution === selected && !disconnected ? view : undefined;
  const state = current?.state;
  const presentation = current?.presentation;
  const hasPresentation = presentation && updateSignedPresentation(presentation.spec, presentation.patches);
  const localInput = current && localInputs[selected];
  const input = localInput?.text || current?.input;
  const attachmentName = localInput?.attachment?.name;
  const output = textMessage(state?.output_json ?? null, readReply);
  const previousTurns = !disconnected && earlier && earlier.page === page && earlier.selected === selected
    ? earlier.turns : [];
  const actions = state && presentation?.revision === state.revision ? presentation.actions : [];
  const report = useRef(onTaskState);
  report.current = onTaskState;
  useEffect(() => {
    if (state && presentation && state.execution === thread.id &&
        presentation.applicationDigest === thread.applicationDigest &&
        presentation.revision === state.revision) report.current?.(state, presentation);
  }, [state, presentation, thread.id, thread.applicationDigest]);
  // Never expose an earlier turn's actions or replace a draft on tab return.
  const section = selected === thread.id && hasPresentation &&
    state?.status === "completed" && state.execution === thread.id &&
    presentation.revision === state.revision && presentation.applicationDigest === thread.applicationDigest &&
    afterSummary?.revision === state.revision ? afterSummary : undefined;
  const busy = uploading || sending || !!pending || !!draft || !!attached;
  const refreshOverview = section?.refresh;
  useEffect(() => {
    if (!refreshOverview || !section?.spec.refreshOnReturn || busy || submissionFile) return;
    const visible = () => {
      if (!document.hidden && !activeCommand.current) refreshOverview();
    };
    document.addEventListener("visibilitychange", visible);
    return () => document.removeEventListener("visibilitychange", visible);
  }, [refreshOverview, section?.spec.refreshOnReturn, busy, submissionFile]);
  const canCancel = !!state && !terminal(state.status);

  async function manage(command: "cancel" | "resume") {
    if (!state || !lifetime || activeCommand.current ||
        (command === "cancel" ? !canCancel : state.status !== "runnable")) return;
    activeCommand.current = true;
    setMessageError("");
    try {
      const receipt = command === "cancel"
        ? await client.cancel(state.execution, state.revision, lifetime.signal)
        : await client.resume(state.execution, lifetime.signal, state.revision);
      if (!lifetime.signal.aborted) {
        setView(previous => previous.execution === receipt.execution &&
          (previous.state?.revision ?? -1) < receipt.revision
          ? { ...previous, state: receipt, presentation: undefined }
          : previous);
        refresh();
      }
    } catch {
      if (!lifetime.signal.aborted) setMessageError("Execution update could not be confirmed. Refresh the conversation.");
    } finally {
      activeCommand.current = false;
    }
  }

  const taskLabels = [
    ...actions.map(action => action.label),
    ...(section?.offers.map(offer => {
      const subject = offer.title ?? offer.summary;
      return subject ? offer.label + " · " + subject : offer.label;
    }) ?? []),
  ];
  if (section?.spec.upload && request && !submittedName) taskLabels.push(section.spec.upload.submit);
  const chat = <div className="fg-webchat" data-theme={theme} data-accent={accent}>
    <div className="workspace" data-compact={layout === "compact"}>
      <aside className="rail" data-open={historyOpen} aria-label="Conversation history">
        <div className="identity"><span className="identity-mark" aria-hidden="true">f</span><strong>Fastgentic</strong></div>
        <nav aria-label="Conversation turns">
          <p className="eyebrow">Conversation history</p>
          {(page?.turns ?? []).map((turn, index) => <button key={turn.execution} type="button"
            aria-current={turn.execution === selected ? "page" : undefined} onClick={() => {
              setSelected(turn.execution);
              setHistoryOpen(false);
            }}>{turn.execution === thread.id ? thread.title : `Follow-up ${index + 1}`} · {statusLabels[turn.status]}</button>)}
        </nav>
        {pageError && <p role="status">History unavailable. <button type="button" onClick={refresh}>Retry history</button></p>}
        <nav aria-label="History pages">
          {!!previous.length && <button type="button" onClick={() => {
            setAfter(previous.at(-1) ?? null);
            setPrevious(previous.slice(0, -1));
          }}>Previous page</button>}
          {page?.more && page.cursor && previous.length < 32 && <button type="button" onClick={() => {
            setPrevious([...previous, after]);
            setAfter(page.cursor);
          }}>Next page</button>}
        </nav>
      </aside>
      <section className="chat" aria-label={thread.title}>
        <header className="thread-header">
          <button className="mobile-toggle" type="button" aria-label="History" aria-expanded={historyOpen} onClick={() => {
            setHistoryOpen(!historyOpen); setDetailsOpen(false);
          }}><svg aria-hidden="true" width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"><path d="M3 11a9 9 0 1 1 2 7M3 5v6h6M12 7v5l3 2"/></svg><span>History</span></button>
          <div className="thread-name"><h1>{thread.title}</h1></div>
          <button className="mobile-toggle" type="button" aria-label="Details" aria-expanded={detailsOpen} onClick={() => {
            setDetailsOpen(!detailsOpen); setHistoryOpen(false);
          }}><svg aria-hidden="true" width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8"><rect x="3" y="4" width="18" height="16" rx="3"/><path d="M15 4v16"/></svg><span>Details</span></button>
        </header>
        <div className="transcript" role="region" aria-label="Conversation messages" tabIndex={0}>
          <div className="conversation-body">
            {!schedules && workQueues && <FastgenticWorkInbox key={JSON.stringify(workQueues)} queues={workQueues} client={client} theme={theme} />}
            {previousTurns.map(turn => <div key={turn.execution}>
              {turn.input && <div className="turn user-turn"><span className="speaker">You</span><div className="bubble">{turn.input}</div></div>}
              {turn.output && <div className="turn assistant-turn"><span className="speaker">Fastgentic</span><p>{turn.output}</p></div>}
            </div>)}
            {(input || attachmentName) && <div className="turn user-turn"><span className="speaker">You</span>
              <div className="bubble">{input}{attachmentName && <span className="file-chip">{attachmentName}</span>}</div>
            </div>}
            <div className="turn assistant-turn">
              {taskStage && state?.status === "waiting" && taskStage.revision === state.revision &&
                presentation?.revision === state.revision && selected === thread.id &&
                <section role="status" className="fg-task-stage"><strong>{taskStage.title}</strong><p>{taskStage.detail}</p></section>}
              {hasPresentation && <FastgenticSignedPresentation theme={theme} accent={accent}
                rowNavigation={selected === thread.id && state?.execution === thread.id ? rowNavigation : undefined}
                spec={presentation.spec} patches={presentation.patches} actions={actions}
                sources={state ? presentationSources?.(state.execution, state.revision, state.output_json) : undefined}
                conversation={{ client, id: thread.id, applicationDigest: thread.applicationDigest, sessionGeneration: thread.id }}
                onAction={async (reference, text) => {
                  if (!lifetime || lifetime.signal.aborted) throw new Error("Session ended");
                  try {
                    let result = await client.performPresentationAction(selected, reference, lifetime.signal, text);
                    if (advanceAfterAction) {
                      for (let step = 0; step < 8 && result.status === "runnable"; step++)
                        result = await client.resume(selected, lifetime.signal, result.revision);
                      if (result.status === "failed") throw new Error("Action did not complete");
                    }
                  } finally {
                    if (!lifetime.signal.aborted) refresh();
                  }
                }} />}
              {section && <ActionSection {...section} busy={busy}
                upload={request && section.spec.upload ? {
                  requestId: request.requestId, selected: submissionFile?.name,
                  receipt: submittedName, error: submissionError,
                  select: setSubmissionFile,
                  submit: () => void submitDocument(),
                } : undefined} />}
              {!hasPresentation && output && <p>{output}</p>}
              {!hasPresentation && !output && state && terminal(state.status) && <p>No displayable reply is available.</p>}
            </div>
            {!section && <p role="status">{disconnected ? "Connection interrupted." : state ? statusLabels[state.status] : "Connecting…"}</p>}
            {disconnected && <button className="secondary" type="button" onClick={refresh}>Reconnect</button>}
          </div>
        </div>
        {!actionsOnly && <footer className="composer-footer">
          <div className="composer-area">
            {messageError && <p role="alert" className="connection-notice">{messageError}</p>}
            {uploading && <p role="status" className="connection-notice">Uploading attachment…</p>}
            <form className="composer" aria-label="Message composer" onSubmit={event => { event.preventDefault(); void send(); }}>
              {(attachment || submission) && <input ref={fileInput} type="file" hidden
                accept={submission ? ".pmd" : undefined} onChange={event => {
                const file = event.currentTarget.files?.[0];
                if (file && submission) {
                  setSubmissionFile(file);
                  setMessageError("");
                } else if (file) {
                  void attach(file);
                }
                event.currentTarget.value = "";
              }} />}
              {attached && <div className="attachment-preview"><span>{attached.name}</span>
                <button type="button" disabled={!!pending} onClick={() => setAttached(undefined)}>Remove file</button></div>}
              {!afterSummary?.spec.upload && submittedName && <p role="status" className="connection-notice">Document submitted: {submittedName}</p>}
              {submissionFile && submission && <div className="attachment-preview submission-preview">
                <span>{submissionFile.name}</span>
                <button type="button" disabled={uploading} onClick={() => setSubmissionFile(undefined)}>Remove file</button>
                <button type="button" className="submit-document" disabled={uploading || sending || !!pending} onClick={() => void submitDocument()}>
                  Submit document
                </button>
              </div>}
              <div className="composer-row" data-attachment={!!attachment || !!submission}>
                {(attachment || submission) && <button className="composer-icon attach" type="button"
                  title={submission ? "Choose requested PMD document" : "Attach file"}
                  aria-label={submission ? "Choose requested PMD document" : "Attach file"}
                  disabled={uploading || !!pending || (!!submission && !!submittedName)} onClick={() => fileInput.current?.click()}><span className="clip-icon" aria-hidden="true" /></button>}
                <textarea aria-label="Message" placeholder="Ask a follow-up…" rows={1} maxLength={4096} value={draft}
                  disabled={!!pending} onChange={event => setDraft(event.target.value)}
                  onKeyDown={event => {
                    if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
                      event.preventDefault(); void send();
                    }
                  }} />
                <button className="composer-icon primary" type="submit" title={pending ? "Retry message" : "Send"}
                  aria-label={pending ? "Retry message" : "Send"} disabled={sending || uploading || (!pending && !draft.trim() && !attached)}
                ><span className="arrow-icon" aria-hidden="true" /></button>
              </div>
            </form>
          </div>
        </footer>}
      </section>
      <aside className="context" data-open={detailsOpen} aria-label="Workspace details">
        <h2>Workspace details</h2>
        <section className="context-section"><h3>Active tasks</h3>
          {taskLabels.length ? <ul>{taskLabels.map((label, i) => <li key={i}>{label}</li>)}</ul>
            : <p>{section?.missing ? "Some tasks could not be checked." : section?.previous || section?.next ? "No tasks on this page." : "No active tasks."}</p>}
        </section>
        <section className="context-section"><h3>Sources</h3>
          {presentation?.citations.length ? <ul>{presentation.citations.map(source =>
            <li key={source.reference}>{source.label}</li>)}</ul> : <p>No sources for this turn.</p>}
        </section>
        <section className="context-section"><h3>Background status</h3>
          <p>{state ? statusLabels[state.status] : "Connecting…"}</p>
          {presentation?.notifications.map(notice => <p key={notice.reference}>{notice.label}</p>)}
          {state?.status === "runnable" && <button className="secondary" type="button" disabled={sending} onClick={() => void manage("resume")}>Resume execution</button>}
          {canCancel && <button className="secondary" type="button" disabled={sending} onClick={() => void manage("cancel")}>Cancel execution</button>}
        </section>
      </aside>
    </div>
  </div>;
  return schedules ? <FastgenticSchedules client={client} queues={workQueues} theme={theme}>{chat}</FastgenticSchedules> : chat;
}
