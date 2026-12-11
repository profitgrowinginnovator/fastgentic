import React, { useEffect, useRef, useState } from "react";
export function ClientDate({ session, application }) {
  const [current, setCurrent] = useState(null),
    [suggested, setSuggested] = useState(false),
    [day, setDay] = useState(""),
    [receipt, setReceipt] = useState(""),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function request(share, suggestion = false) {
    if (active.current) return;
    const ctl = new AbortController();
    active.current = ctl;
    setBusy(true);
    setError("");
    setReceipt("");
    try {
      const input = share
        ? { ...current, day: Number(day), sequence: current.sequence + 1 }
        : { case_id: "FG-CONV-001" };
      const r = await session.client.invoke(
        {
          application,
          capability: share
            ? "share_completion_day"
            : suggestion
              ? "review_assistant_day"
              : "current_date_instruction",
          input,
        },
        ctl.signal,
      );
      if (r.status !== "completed")
        throw Error(
          "Refresh the accepted terms and your current proposal before trying again.",
        );
      const row = JSON.parse(r.output_json);
      if (share && !Object.entries(input).every(([k, v]) => row[k] === v))
        throw Error("Unexpected date receipt");
      setSuggested(suggestion);
      setCurrent(suggestion ? { ...row, sequence: row.sequence - 1 } : row);
      setDay(row.day ? String(row.day) : "");
      if (share) setReceipt(r.execution);
    } catch (e) {
      if (!ctl.signal.aborted) {
        setError(e.message);
        setCurrent(null);
      }
    } finally {
      if (!ctl.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return (
    <section aria-label="Completion day instruction">
      <h2>Completion day instruction</h2>
      <button disabled={busy} onClick={() => request(false)}>
        Check my date proposal
      </button>
      {session.routes.includes(application + ".review_assistant_day") && (
        <button disabled={busy} onClick={() => request(false, true)}>
          Review assistant’s suggested day
        </button>
      )}
      {current && (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            request(true);
          }}
        >
          <p>
            Offer revision {current.revision}.{" "}
            {suggested
              ? "Your assistant suggests case day " + current.day + "."
              : current.sequence
                ? "Last proposed case day " + current.day + "."
                : "No date shared yet."}
          </p>
          <label>
            Proposed case day{" "}
            <input
              required
              type="number"
              min="1"
              max="365"
              value={day}
              onChange={(e) => setDay(e.target.value)}
            />
          </label>
          <button disabled={busy}>Share day with estate firm</button>
        </form>
      )}
      {receipt && <p role="status">Date instruction recorded · {receipt}</p>}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
