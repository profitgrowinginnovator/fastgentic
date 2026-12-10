import React, { useEffect, useRef, useState } from "react";
export function EvidenceDecision({ session }) {
  const [prompt, setPrompt] = useState(null),
    [message, setMessage] = useState(""),
    [busy, setBusy] = useState(false);
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function act(choice) {
    if (active.current) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setMessage("");
    try {
      if (!choice) {
        setPrompt(null);
        const r = await session.client.invoke(
          {
            application: "buyerlegal",
            capability: "pending_evidence",
            input: { case_id: "FG-CONV-001" },
          },
          controller.signal,
        );
        if (r.status !== "completed")
          throw Error("No pending evidence decision is available.");
        const data = JSON.parse(r.output_json);
        if (
          data.case_id !== "FG-CONV-001" ||
          !/^[a-f0-9]{64}$/.test(data.evidence) ||
          !Number.isSafeInteger(data.event_revision)
        )
          throw Error("Invalid evidence reference.");
        setPrompt(data);
      } else {
        const r = await session.client.deliver(
          {
            execution: prompt.execution,
            revision: prompt.event_revision,
            subscription: "evidence_decision",
            event_id:
              "evidence-" + prompt.execution + "-" + prompt.event_revision,
            payload: { choice },
          },
          controller.signal,
        );
        if (
          r.execution !== prompt.execution ||
          !["runnable", "completed"].includes(r.status)
        )
          throw Error("Refresh the enquiry before deciding.");
        setPrompt(null);
        setMessage(
          choice === "accept"
            ? "Acceptance submitted."
            : "Reopening requested.",
        );
      }
    } catch (e) {
      if (!controller.signal.aborted) {
        setPrompt(null);
        setMessage(e.message || "Refresh the enquiry and try again.");
      }
    } finally {
      if (!controller.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return (
    <section aria-label="Seller response" aria-busy={busy}>
      <h2>Seller response</h2>
      <button disabled={busy} onClick={() => act()}>
        Check for authorised evidence
      </button>
      {prompt && (
        <>
          <p>
            {prompt.subject} · Revision {prompt.revision}
          </p>
          <p>{prompt.reason}</p>
          <p>
            Evidence reference <code>{prompt.evidence}</code>
          </p>
          <button disabled={busy} onClick={() => act("accept")}>
            Accept seller evidence
          </button>
          <button disabled={busy} onClick={() => act("reopen")}>
            Reopen seller enquiry
          </button>
        </>
      )}
      {message && <p role="status">{message}</p>}
    </section>
  );
}
