import { FastgenticNotificationList } from "@fastgentic/react";
import React, { useEffect, useRef, useState } from "react";
import { watchProjection } from "@fastgentic/client";

export function CaseUpdates({ session, caseId, sequence, onUpdate }) {
  const [watch, setWatch] = useState(false),
    [message, setMessage] = useState(""),
    [notices, setNotices] = useState([]);
  const current = useRef(sequence),
    apply = useRef(onUpdate);
  useEffect(() => {
    current.current = sequence;
    apply.current = onUpdate;
  }, [sequence, onUpdate]);
  useEffect(() => {
    if (!watch) return;
    const owner = new AbortController();
    let run;
    async function follow() {
      run?.abort();
      if (owner.signal.aborted) return;
      if (document.hidden || !navigator.onLine) {
        setMessage("Updates paused until this tab reconnects.");
        return;
      }
      const subscription = new AbortController();
      run = subscription;
      const signal = AbortSignal.any([owner.signal, subscription.signal]);
      setMessage("Watching shared progress.");
      try {
        for await (const latest of watchProjection(
          async (signal) => {
            const reply = await session.client.invoke(
              {
                application: "coordinator",
                capability: "assigned_case",
                input: { case_id: caseId },
              },
              signal,
            );
            if (reply.status !== "completed")
              throw Error("Case access unavailable");
            const row = JSON.parse(reply.output_json);
            if (row.case_id !== caseId) throw Error("Unexpected case");
            return { row, sequence: row.sequence, execution: reply.execution };
          },
          current.current,
          signal,
        )) {
          if (signal.aborted) break;
          if (latest.sequence <= current.current) continue;
          current.current = latest.sequence;
          apply.current(latest.row, latest.execution);
          setNotices((previous) => [
            ...previous.slice(-31),
            {
              sequence: latest.sequence,
              text:
                "Change " +
                latest.sequence +
                " · offer revision " +
                latest.row.revision,
            },
          ]);
          setMessage("Shared progress updated · change " + latest.sequence);
        }
        if (!signal.aborted) {
          setWatch(false);
          setMessage("Watching finished. Resume to check for newer progress.");
        }
      } catch {
        if (!signal.aborted) {
          setWatch(false);
          setMessage(
            "Updates stopped. Refresh the case and check access before resuming.",
          );
        }
      }
    }
    void follow();
    for (const event of ["online", "offline"])
      window.addEventListener(event, follow);
    document.addEventListener("visibilitychange", follow);
    return () => {
      owner.abort();
      run?.abort();
      for (const event of ["online", "offline"])
        window.removeEventListener(event, follow);
      document.removeEventListener("visibilitychange", follow);
    };
  }, [watch, session, caseId]);
  return (
    <div>
      <button
        onClick={() => {
          if (watch) setMessage("Shared progress monitoring stopped.");
          setWatch((v) => !v);
        }}
      >
        {watch ? "Stop watching" : "Watch shared progress"}
      </button>
      {message && <p role="status">{message}</p>}
      {(watch || notices.length > 0) && (
        <FastgenticNotificationList
          spec={{
            component: "NotificationList@1",
            title: "Updates seen in this session",
            empty: "No new shared changes observed.",
          }}
          items={notices}
        />
      )}
    </div>
  );
}
