import React, { useEffect, useRef, useState } from "react";
import { FastgenticDateNegotiator } from "@fastgentic/react";
import spec from "./date-view.json";
export function Dates({ session }) {
  const [data, setData] = useState(null),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  const route = session.actor + "_suggest_date";
  async function request(day) {
    if (active.current) return;
    const c = new AbortController();
    active.current = c;
    setBusy(true);
    setError("");
    async function run(cap, input) {
      const r = await session.client.invoke(
        {
          application: "coordinator",
          capability: cap,
          input: { case_id: "FG-CONV-001", ...input },
        },
        c.signal,
      );
      if (r.status !== "completed") throw Error("Date unavailable");
      return JSON.parse(r.output_json);
    }
    try {
      if (day !== undefined)
        await run(route, {
          revision: data.revision,
          previous: data[session.actor + "_sequence"],
          day,
        });
      const next = await run("date_proposals", {});
      if (!c.signal.aborted) setData(next);
    } catch {
      if (!c.signal.aborted)
        setError(
          "Date could not be confirmed. Check your signed availability window and refresh the dates before retrying.",
        );
    } finally {
      if (!c.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return (
    <section aria-label="Completion date" aria-busy={busy}>
      <h2>Completion date</h2>
      <button disabled={busy} onClick={() => void request()}>
        Refresh completion dates
      </button>
      {data && (
        <FastgenticDateNegotiator
          spec={spec}
          record={data}
          busy={busy}
          onSuggest={
            session.routes.includes("coordinator." + route)
              ? (day) => void request(day)
              : undefined
          }
        />
      )}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
