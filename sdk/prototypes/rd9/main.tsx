import "@fastgentic/react/presentation.css";
import "@fastgentic/react/webchat.css";
import "./workspace.css";
import React, { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { FastgenticSignedPresentation } from "@fastgentic/react";
import { workspaces } from "./fixtures";

type Workspace = typeof workspaces[number];
type Turn = { question: string; answer: string; attachment?: string };

function WorkspaceChat({ workspace, theme }: { workspace: Workspace; theme: "light" | "dark" }) {
  const [topic, setTopic] = useState<string>(workspace.title);
  const [transcripts, setTranscripts] = useState<Record<string, Turn[]>>({});
  const [draft, setDraft] = useState("");
  const [attachment, setAttachment] = useState("");
  const [decision, setDecision] = useState<{ action: string; reason?: string }>();
  const [sourceOpen, setSourceOpen] = useState(false);
  const [pending, setPending] = useState<Turn | null>(null);
  const [streaming, setStreaming] = useState(false);
  const [connected, setConnected] = useState(true);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [detailsOpen, setDetailsOpen] = useState(false);
  const [attachmentError, setAttachmentError] = useState("");
  const fileInput = useRef<HTMLInputElement>(null);
  const end = useRef<HTMLDivElement>(null);
  const turns = transcripts[topic] ?? [];
  const scoped = topic === workspace.title;

  useEffect(() => {
    if (!streaming || !connected || !pending) return;
    const text = scoped ? workspace.followUp : "This sample conversation is ready. Start with a question or attach a file to see the workspace flow.";
    const timer = window.setTimeout(() => {
      const answer = text.slice(0, pending.answer.length + 9);
      if (answer.length < text.length) {
        setPending({ ...pending, answer });
        return;
      }
      setTranscripts(previous => ({ ...previous, [topic]: [...(previous[topic] ?? []), { ...pending, answer }] }));
      setPending(null);
      setStreaming(false);
    }, 52);
    return () => window.clearTimeout(timer);
  }, [connected, pending, scoped, streaming, topic, workspace]);

  useEffect(() => {
    if (pending || turns.length) end.current?.scrollIntoView({ block: "end" });
  }, [pending, turns.length]);

  function send() {
    if ((!draft.trim() && !attachment) || pending || !connected) return;
    setPending({ question: draft.trim(), answer: "", attachment: attachment || undefined });
    setDraft("");
    setAttachment("");
    setStreaming(true);
  }

  function switchTopic(next: string) {
    setTopic(next);
    setDraft("");
    setAttachment("");
    setAttachmentError("");
    setPending(null);
    setStreaming(false);
    setHistoryOpen(false);
  }

  function turnView(turn: Turn, key: number) {
    return <React.Fragment key={key}>
      <div className="turn user-turn"><span className="speaker">You</span>
        <div className="bubble">{turn.question}{turn.attachment && <span className="file-chip">{turn.attachment}</span>}</div>
      </div>
      <div className="turn assistant-turn"><span className="speaker">Fastgentic</span>
        <p>{turn.answer || (streaming ? "Preparing a reply…" : "Reply stopped.")}</p>
      </div>
    </React.Fragment>;
  }

  return <>
    <aside className="rail" data-open={historyOpen} aria-label="Conversation history">
      <div className="identity"><span className="identity-mark" aria-hidden="true">f</span><div><strong>Fastgentic</strong><small>{workspace.team}</small></div></div>
      <button className="new-thread" type="button" onClick={() => switchTopic("New conversation")}><span aria-hidden="true">＋</span> New conversation</button>
      <nav aria-label="Conversations">
        <p className="eyebrow">Conversations</p>
        {[...workspace.topics, ...(topic === "New conversation" ? [topic] : [])].map(item =>
          <button type="button" key={item} aria-current={item === topic ? "page" : undefined}
            onClick={() => switchTopic(item)}>{item}</button>)}
      </nav>
      <div className="profile"><span className="profile-avatar" aria-hidden="true">{workspace.user.split(" ").map(part => part[0]).join("")}</span>
        <div><strong>{workspace.user}</strong><small>{workspace.name}</small></div>
      </div>
    </aside>
    <main className="chat" aria-labelledby="thread-title">
      <header className="thread-header">
        <button className="mobile-toggle" type="button" aria-expanded={historyOpen} onClick={() => { setHistoryOpen(!historyOpen); setDetailsOpen(false); }}>History</button>
        <div className="thread-name"><span className="eyebrow">{workspace.name}</span><h1 id="thread-title">{topic}</h1></div>
        <button className="mobile-toggle" type="button" aria-expanded={detailsOpen} onClick={() => { setDetailsOpen(!detailsOpen); setHistoryOpen(false); }}>Details</button>
      </header>
      <div className="transcript" role="region" aria-label="Conversation messages" tabIndex={0}>
        <div className="conversation-body">
          {scoped && <>
            <div className="turn user-turn"><span className="speaker">You</span><div className="bubble">{workspace.question}</div></div>
            <div className="turn assistant-turn"><span className="speaker">Fastgentic</span><p>{workspace.answer}</p>
              <FastgenticSignedPresentation theme={theme} spec={workspace.spec}
                patches={decision ? workspace.decisionPatches(decision.action, decision.reason) : undefined}
                actions={decision ? [] : workspace.actions} onAction={async (reference, reason) => {
                  const action = workspace.actions.find(offer => offer.reference === reference);
                  if (action) setDecision({ action: action.id, reason });
                }} />
              {decision && <p className="completion" role="status">Review updated.</p>}
            </div>
          </>}
          {!scoped && !turns.length && !pending && <div className="empty">
            <h2>Start a conversation</h2><p>Ask a question or attach a file.</p>
          </div>}
          {turns.map(turnView)}
          {pending && turnView(pending, turns.length)}
          <div ref={end} />
        </div>
      </div>
      <footer className="composer-footer">
        <div className="composer-area">
          {!connected && <div className="connection-notice" role="status">Connection paused. <button type="button" onClick={() => setConnected(true)}>Reconnect</button></div>}
          {pending && !streaming && <div className="connection-notice" role="status">Reply paused. <button type="button" onClick={() => setStreaming(true)}>Continue reply</button></div>}
          <form className="composer" aria-label="Message composer" onSubmit={event => { event.preventDefault(); send(); }}>
            <input ref={fileInput} type="file" hidden onChange={event => {
              const file = event.currentTarget.files?.[0];
              if (file) {
                const allowed = file.size <= 10_000_000;
                setAttachment(allowed ? file.name : "");
                setAttachmentError(allowed ? "" : "Choose a file smaller than 10 MB.");
              }
              event.currentTarget.value = "";
            }} />
            {attachment && <div className="attachment-preview"><span>{attachment}</span><button type="button" onClick={() => setAttachment("")}>Remove file</button></div>}
            {attachmentError && <p className="attachment-error" role="alert">{attachmentError}</p>}
            <div className="composer-row">
              <button type="button" className="composer-icon attach" aria-label="Attach file" title="Attach file"
                onClick={() => fileInput.current?.click()}><span className="clip-icon" aria-hidden="true" /></button>
              <textarea aria-label="Message" placeholder="Ask a follow-up…" maxLength={4096} rows={1} value={draft}
                onChange={event => setDraft(event.target.value)}
                onKeyDown={event => {
                  if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
                    event.preventDefault();
                    send();
                  }
                }} />
              {streaming ? <button className="composer-icon primary" type="button" aria-label="Stop reply" title="Stop reply"
                onClick={() => setStreaming(false)}><span className="stop-icon" aria-hidden="true" /></button>
                : <button className="composer-icon primary" type="submit" aria-label="Send" title="Send"
                  disabled={!connected || !!pending || (!draft.trim() && !attachment)}><span className="arrow-icon" aria-hidden="true" /></button>}
            </div>
          </form>
        </div>
      </footer>
    </main>
    <aside className="context" data-open={detailsOpen} aria-label="Workspace details">
      <h2>Workspace details</h2>
      <section className="context-section"><h3>Active tasks</h3>
        {scoped && !decision ? <div className="context-card"><span className="task-dot" aria-hidden="true" /><div><strong>{workspace.task}</strong><small>{workspace.taskDetail}</small></div></div> : <p>No active tasks.</p>}
      </section>
      <section className="context-section"><h3>Sources</h3>
        {scoped ? <>
          <button className="source-button" type="button" aria-expanded={sourceOpen} onClick={() => setSourceOpen(!sourceOpen)}>{workspace.document}<span aria-hidden="true">{sourceOpen ? "−" : "+"}</span></button>
          {sourceOpen && <p className="source-text">{workspace.documentText}</p>}
        </> : <p>No sources for this conversation.</p>}
      </section>
      <section className="context-section status-section"><h3>Background status</h3>
        <p className="connection-label"><span data-connected={connected} aria-hidden="true" />{connected ? "Connected" : "Connection paused"}</p>
        <button className="secondary" type="button" onClick={() => setConnected(!connected)}>{connected ? "Simulate disconnect" : "Reconnect workspace"}</button>
      </section>
    </aside>
  </>;
}

function Prototype() {
  const [host, setHost] = useState(0);
  const [theme, setTheme] = useState<"light" | "dark">("light");
  const [compact, setCompact] = useState(false);
  return <div className="preview fg-webchat" data-theme={theme}>
    <header className="preview-bar">
      <div className="preview-title"><strong>Workspace preview</strong><span>Sample data · simulated replies</span></div>
      <div className="preview-controls">
        <label className="host-control"><span className="visually-hidden">Host</span><select value={host} onChange={event => setHost(Number(event.target.value))}>
          {workspaces.map((workspace, index) => <option key={workspace.name} value={index}>{workspace.name}</option>)}
        </select></label>
        <fieldset className="layout-control">
          <legend className="visually-hidden">Layout</legend>
          <label><input type="radio" name="layout" checked={!compact} onChange={() => setCompact(false)} /><span>Full page</span></label>
          <label><input type="radio" name="layout" checked={compact} onChange={() => setCompact(true)} /><span>Compact</span></label>
        </fieldset>
        <button className="theme-control" type="button" aria-label="Dark theme" aria-pressed={theme === "dark"} title="Toggle dark theme"
          onClick={() => setTheme(theme === "light" ? "dark" : "light")}><span aria-hidden="true" /></button>
      </div>
    </header>
    <div className="workspace" data-compact={compact}>
      <WorkspaceChat key={host} workspace={workspaces[host]} theme={theme} />
    </div>
  </div>;
}

const root = document.getElementById("root");
if (root) createRoot(root).render(<Prototype />);
