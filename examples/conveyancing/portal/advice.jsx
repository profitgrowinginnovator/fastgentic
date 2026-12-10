import { FastgenticEvidencePanel } from "@fastgentic/react";
import React, { useEffect, useRef, useState } from "react";
const labels = {
  customer: "Explain funding and survey evidence",
  negotiation: "Assess the survey proposal",
  aml: "Review deposit evidence",
  enquiry: "Draft a legal enquiry",
  draft_contract: "Draft a contract clause",
  fraud: "Review a change of payment details",
};
export function Advice({ session }) {
  const routes = session.routes.filter((r) =>
    Object.hasOwn(labels, r.split(".")[1]),
  );
  const [route, setRoute] = useState(routes[0]),
    [question, setQuestion] = useState(""),
    [assessment, setAssessment] = useState(null),
    [source, setSource] = useState(null),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function run(citation) {
    if (active.current || !route) return;
    const c = new AbortController();
    active.current = c;
    setBusy(true);
    setError("");
    setSource(null);
    if (!citation) setAssessment(null);
    try {
      const [application, cap] = route.split(".");
      const r = await session.client.invoke(
        {
          application,
          capability: cap,
          input: citation
            ? {
                case_id: "FG-CONV-001",
                citation: { id: citation.id, version: citation.version },
              }
            : { case_id: "FG-CONV-001", question: question.trim() },
        },
        c.signal,
      );
      if (r.status !== "completed") throw Error("Execution incomplete");
      const data = JSON.parse(r.output_json);
      if (citation) {
        if (
          data.id !== citation.id ||
          data.version !== citation.version ||
          typeof data.text !== "string" ||
          data.text.length > 12000
        )
          throw Error("Source mismatch");
        if (!c.signal.aborted) setSource(data);
      } else {
        if (
          data.status !== "draft" ||
          typeof data.text !== "string" ||
          !data.text ||
          !Array.isArray(data.citations) ||
          !data.citations.length ||
          data.citations.length > 16 ||
          !data.citations.every(
            (v) =>
              /^[a-z][a-z0-9-]{0,79}$/.test(v.id) &&
              Number.isSafeInteger(v.version) &&
              v.version > 0,
          )
        )
          throw Error("Invalid advisory evidence");
        if (!c.signal.aborted)
          setAssessment({ ...data, execution: r.execution });
      }
    } catch {
      if (!c.signal.aborted)
        setError(
          citation
            ? "This version could not be retrieved with your current access."
            : "No evidence-backed draft was returned. Check the local model and case access.",
        );
    } finally {
      if (!c.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return (
    <section aria-busy={busy}>
      <h1>Case advice</h1>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void run();
        }}
      >
        {routes.length > 1 && (
          <label>
            Review topic
            <select
              disabled={busy}
              value={route}
              onChange={(e) => {
                setRoute(e.target.value);
                setSource(null);
                setAssessment(null);
              }}
            >
              {routes.map((r) => (
                <option key={r} value={r}>
                  {labels[r.split(".")[1]]}
                </option>
              ))}
            </select>
          </label>
        )}
        <label>
          Question about the case
          <textarea
            required
            maxLength={500}
            value={question}
            onChange={(e) => setQuestion(e.target.value)}
          />
        </label>
        <button disabled={busy || !question.trim()}>Ask case assistant</button>
      </form>
      {assessment && (
        <article>
          <h2>Draft response</h2>
          <p>{assessment.text}</p>
          <p>
            Execution <code>{assessment.execution}</code>
          </p>
          <FastgenticEvidencePanel
            spec={{
              component: "EvidencePanel@1",
              title: "Sources",
              empty: "No sources returned.",
            }}
            items={assessment.citations.map(({ id, version }) => ({
              id,
              version,
            }))}
            busy={busy}
            open={(c) => void run(c)}
          />
        </article>
      )}
      {source && (
        <section aria-label="Retrieved source">
          <h2>{source.text.split("\n")[0].replace(/^#+\s*/, "")}</h2>
          <p>
            {source.id} · version {source.version}
          </p>
          <pre style={{ whiteSpace: "pre-wrap" }}>{source.text}</pre>
        </section>
      )}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
