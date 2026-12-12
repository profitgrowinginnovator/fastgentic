import React, { useEffect, useRef, useState } from "react";
export function ClientPrice({ session, application }) {
  const [terms, setTerms] = useState(null),
    [message, setMessage] = useState(""),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function invoke(decision) {
    if (active.current) return;
    const ctl = new AbortController();
    active.current = ctl;
    setBusy(true);
    setError("");
    setMessage("");
    try {
      const capability = decision ? "instruct_estate" : "read_circulation";
      const input = decision
        ? { ...terms, decision }
        : { case_id: "FG-CONV-001" };
      if (!decision) setTerms(null);
      const response = await session.client.invoke(
        { application, capability, input },
        ctl.signal,
      );
      if (response.status !== "completed")
        throw Error("No current instruction receipt");
      const row = JSON.parse(response.output_json);
      if (decision) {
        if (!Object.entries(input).every(([k, v]) => row[k] === v))
          throw Error("Instruction receipt mismatch");
        setMessage("Instruction recorded · " + response.execution);
        setTerms(null);
      } else setTerms(row);
    } catch (e) {
      if (!ctl.signal.aborted) setError(e.message);
    } finally {
      if (!ctl.signal.aborted) {
        setBusy(false);
        active.current = null;
      }
    }
  }
  return (
    <section aria-label="Estate price instruction">
      <h2>Estate price instruction</h2>
      <button disabled={busy} onClick={() => invoke()}>
        Check circulated terms
      </button>
      {terms && (
        <>
          <p>
            Revision {terms.revision} ·{" "}
            {new Intl.NumberFormat("en-GB", {
              style: "currency",
              currency: "GBP",
            }).format(terms.price_pence / 100)}
          </p>
          <p>
            Share your decision on these terms with the appointed estate firm.
          </p>
          <button disabled={busy} onClick={() => invoke("accept")}>
            Accept and share
          </button>
          <button disabled={busy} onClick={() => invoke("decline")}>
            Decline and share
          </button>
        </>
      )}
      {message && <p role="status">{message}</p>}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
