import { FastgenticHumanTaskInbox } from "@fastgentic/react";
const inbox = {
  component: "HumanTaskInbox@1",
  title: "Available gift reviews",
  taskLabel: "Gift declaration review",
  empty: "No gift reviews assigned or available.",
  actions: [
    {
      id: "claim",
      label: "Claim declaration review",
      status: "Available review",
    },
    { id: "open", label: "Open review notes", status: "Claimed review" },
  ],
};
import React, { useEffect, useRef, useState } from "react";
export function GiftInbox({ session }) {
  const [tasks, setTasks] = useState(null),
    [draft, setDraft] = useState(null),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function load(claim, action = "claim") {
    if (active.current) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setError("");
    try {
      if (claim && action === "claim")
        await session.client.claimTask(
          claim.task,
          claim.revision,
          controller.signal,
        );
      if (claim && action === "open") {
        const evidence = await session.client.invoke(
          {
            application: "buyerfunding",
            capability: "read_gift",
            input: { case_id: "FG-CONV-001", revision: 1 },
          },
          controller.signal,
        );
        if (evidence.status !== "completed")
          throw Error("Evidence unavailable");
        const { task, digest } = JSON.parse(evidence.output_json);
        if (task !== claim.task)
          throw Error("Document no longer belongs to this task");
        const review = await session.client.openReview(
          task,
          claim.revision,
          digest,
          controller.signal,
        );
        if (!controller.signal.aborted)
          setDraft({
            task,
            revision: claim.revision,
            digest,
            text: review.findings ?? "",
          });
      } else if (claim && action === "save") {
        await session.client.saveReviewDraft(
          claim.task,
          claim.revision,
          claim.digest,
          claim.text,
          controller.signal,
          crypto.randomUUID(),
        );
        if (!controller.signal.aborted) setDraft(null);
      } else if (!controller.signal.aborted) setDraft(null);
      const tasks = await session.client.listTasks(controller.signal);
      if (!controller.signal.aborted) setTasks(tasks);
    } catch {
      if (!controller.signal.aborted) {
        setDraft(null);
        setTasks(null);
        setError(
          "Could not retrieve or claim the task. Refresh the inbox to check its current revision.",
        );
      }
    } finally {
      if (!controller.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return (
    <section aria-busy={busy}>
      <h2>Gift review inbox</h2>
      <button disabled={busy} onClick={() => void load()}>
        Refresh gift inbox
      </button>
      {error && <p role="alert">{error}</p>}
      {tasks && (
        <FastgenticHumanTaskInbox
          spec={inbox}
          tasks={tasks.map((t) => ({
            ...t,
            action: t.revision === 0 ? "claim" : "open",
          }))}
          busy={busy}
          commands={{
            claim: (t) => void load(t),
            open: (t) => void load(t, "open"),
          }}
        />
      )}
      {draft && (
        <div>
          <label>
            Review findings
            <textarea
              value={draft.text}
              maxLength={2048}
              onChange={(e) => setDraft({ ...draft, text: e.target.value })}
            />
          </label>
          <button
            disabled={busy || !draft.text.trim()}
            onClick={() => void load(draft, "save")}
          >
            Save review notes
          </button>
        </div>
      )}
    </section>
  );
}
