import { gallerySources, sourceElements, sourceKeys } from "./sources";
import "@fastgentic/react/presentation.css";
import "./gallery.css";
import { SigningSandbox } from "./signing";
import React, { useState } from "react";
import { createRoot } from "react-dom/client";
import { FastgenticSignedPresentation, updateSignedPresentation } from "@fastgentic/react";

const workspace = {
  root: "workspace",
  catalogue: "fastgentic.presentation@1",
  elements: {
    workspace: { type: "Stack", props: { gap: "spacious" }, children: ["heading", "summary", "records", "pages", "conversation", "documentTools"] },
    ...sourceElements,
    documentTools: { type: "Card", props: { title: "Documents and activity" }, children: sourceKeys },
    conversation: { type: "ConversationTable", props: { title: "Conversation history" } },
    heading: { type: "Heading", props: { text: "Workspace" } },
    summary: { type: "Grid", props: { columns: 2 }, children: ["metric", "chart"] },
    metric: { type: "KPI", props: { label: "Open requests", value: "4", detail: "2 await a decision" } },
    chart: { type: "BarChart", props: { title: "Requests by state", series: [{ label: "Waiting", value: 2 }, { label: "In review", value: 2 }] } },
    records: { type: "Card", props: { title: "Request review" }, children: ["status", "detail", "table", "guidance", "decision"] },
    status: { type: "StatusBadge", props: { label: "Waiting for review", tone: "warning" } },
    detail: { type: "RecordDetail", props: { title: "Request details", rows: [{ label: "Requester", value: "Operations" }] } },
    table: { type: "RecordTable", props: { title: "Review checklist", headers: ["Item", "Status"], rows: [{ id: "evidence", cells: ["Evidence", "Available"] }] } },
    pages: {
      type: "PagedTable",
      props: {
        source: "sample_requests",
        title: "Paged requests",
        key: "id",
        columns: [{ field: "label", label: "Description", format: "text" }],
      },
    },
    guidance: { type: "Accordion", props: { title: "Review guidance" }, children: ["answer"] },
    answer: {
      type: "Answer",
      props: {
        text: "Review the evidence before deciding. If the supporting document has a different revision, reopen the request and compare the submitted version with the version recorded in the review. Example reference " + "A".repeat(96),
      },
    },
    decision: { type: "ActionButton", props: { actionId: "approve", confirmation: "I reviewed the fixture" }, on: { press: { action: "approve" } } },
  },
};

const conversationDigest = "c".repeat(64);
const conversation = {
  id: "sample-thread",
  applicationDigest: conversationDigest,
  sessionGeneration: "catalogue-fixture",
  client: {
    async conversation() {
      return {
        applicationDigest: conversationDigest, cursor: "sample-thread", more: false,
        turns: [{ execution: "sample-thread", status: "completed" as const, revision: 2,
          inputReference: "sample-thread:input", outputReference: "sample-thread:output" }],
      };
    },
  },
};

const pageSources = new Map([["sample_requests", {
  sessionGeneration: "catalogue-fixture",
  async read(after: number | null) {
    const id = after === null ? 1 : 2;
    return { rows: [{ id, label: id === 1 ? "Request Alpha" : "Request Bravo" }],
      next: id === 1 ? 1 : null };
  },
}]]);

const feedback = [
  ["loading", "Loading records", "The current view is being prepared."],
  ["empty", "No matching records", "Try broadening your search."],
  ["error", "Records could not be loaded", "Refresh the view to try again."],
  ["permission-denied", "Access required", "Ask the workspace owner for access."],
  ["reconnecting", "Reconnecting", "Your current view is still available."],
] as const;

function Gallery() {
  const [theme, setTheme] = useState<"light" | "dark">("light");
  const [status, setStatus] = useState("");
  const [revision, setRevision] = useState(0);
  const [spec, setSpec] = useState<unknown>(workspace);
  const [source, setSource] = useState(() => JSON.stringify(workspace, null, 2));
  const [specError, setSpecError] = useState("");

  function applySource() {
    try {
      const next: unknown = JSON.parse(source);
      if (!updateSignedPresentation(next)) {
        setSpecError("This JSON is outside the supported catalogue.");
        return;
      }
      setSpec(next);
      setSpecError("");
    } catch {
      setSpecError("Enter valid JSON.");
    }
  }
  return (
    <main className="gallery" data-theme={theme}>
      <header className="gallery-header">
        <div>
          <h1>Catalogue gallery</h1>
          <p>Synthetic fixtures for the shared presentation renderer.</p>
        </div>
        <label>Appearance
          <select value={theme} onChange={event => setTheme(event.target.value === "dark" ? "dark" : "light")}>
            <option value="light">Light</option>
            <option value="dark">Dark</option>
          </select>
        </label>
      </header>
      <button type="button" onClick={() => setRevision(value => value + 1)}>Reissue fixture action</button>
      <details className="gallery-source">
        <summary>Try the JSON definition</summary>
        <label>
          Presentation JSON
          <textarea value={source} maxLength={65536} spellCheck={false}
            onChange={(event) => setSource(event.target.value)} />
        </label>
        <button type="button" onClick={applySource}>Apply JSON</button>
        {specError && <p role="alert">{specError}</p>}
      </details>
      <FastgenticSignedPresentation spec={spec} theme={theme} pageSources={pageSources}
        conversation={conversation} sources={gallerySources}
        actions={[{ id: "approve", label: "Try fixture approval", reference: revision.toString(16).padStart(64, "0") }]}
        onAction={async () => { setStatus("Fixture action received."); }} />
      {status && <p role="status">{status}</p>}
      <SigningSandbox theme={theme} />
      <section aria-labelledby="feedback-heading" className="gallery-feedback">
        <h2 id="feedback-heading">Feedback states</h2>
        {feedback.map(([kind, title, detail]) => (
          <FastgenticSignedPresentation key={kind} theme={theme}
            spec={{ root: "state", elements: { state: { type: "PresentationState", props: { kind, title, detail } } } }} />
        ))}
      </section>
    </main>
  );
}

const root = document.getElementById("root");
if (root) createRoot(root).render(<Gallery />);
