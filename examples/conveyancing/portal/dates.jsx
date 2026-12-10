import React, { useEffect, useRef, useState } from "react";
import { FastgenticDateNegotiator } from "@fastgentic/react";
import spec from "./date-view.json";
import { LegalConsent } from "./legal-consent.jsx";
export function Dates({ session, record }) {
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
      let next;
      for (let attempt = 0; attempt < 3; attempt++) {
        try {
          next = await run("date_proposals", {});
          break;
        } catch (error) {
          if (
            c.signal.aborted ||
            attempt === 2 ||
            ![422, 429, 503, 504].includes(error.status)
          )
            throw error;
          await new Promise((resolve) =>
            setTimeout(resolve, 500 * (attempt + 1)),
          );
        }
      }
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
      <LegalConsent
        key={record.revision}
        session={session}
        record={record}
        agreed={data?.revision === record.revision ? data.agreed_day : 0}
      />
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
