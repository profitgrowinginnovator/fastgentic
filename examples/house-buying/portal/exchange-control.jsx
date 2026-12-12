import React, { useEffect, useRef, useState } from "react";
export function ExchangeControl({ session, record, refresh }) {
  const [reference, setReference] = useState(""),
    [receipt, setReceipt] = useState(""),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const pending = useRef(null);
  useEffect(() => () => pending.current?.abort(), []);
  const ready = record.stage === "pre_exchange" && record.exchange_ready === 1;
  async function exchange() {
    if (pending.current || !ready || !reference.trim()) return;
    const c = new AbortController();
    pending.current = c;
    setBusy(true);
    setError("");
    try {
      const proof = JSON.stringify([
        "fastgentic.exchange.v1",
        record.case_id,
        record.revision,
        record.price_pence,
        reference.trim(),
      ]);
      const evidence = Array.from(
        new Uint8Array(
          await crypto.subtle.digest(
            "SHA-256",
            new TextEncoder().encode(proof),
          ),
        ),
        (b) => b.toString(16).padStart(2, "0"),
      ).join("");
      const result = await session.client.invoke(
        {
          application: "coordinator",
          capability: "exchange",
          input: {
            case_id: record.case_id,
            revision: record.revision,
            evidence,
          },
        },
        c.signal,
      );
      if (result.status !== "completed") throw Error();
      const row = JSON.parse(result.output_json);
      if (
        row.event !== "exchanged" ||
        row.case_id !== record.case_id ||
        row.revision !== record.revision ||
        row.evidence !== evidence
      )
        throw Error();
      if (!c.signal.aborted) {
        setReceipt(result.execution);
        await refresh();
      }
    } catch {
      if (!c.signal.aborted)
        setError(
          "Could not confirm exchange. Refresh the case and verify the current revision before retrying.",
        );
    } finally {
      if (!c.signal.aborted) {
        setBusy(false);
        pending.current = null;
      }
    }
  }
  return (
    <section aria-label="Exchange recording" aria-busy={busy}>
      <h2>Record exchange</h2>
      <label>
        Exchange reference{" "}
        <input
          maxLength={120}
          disabled={!ready || busy}
          value={reference}
          onChange={(e) => setReference(e.target.value)}
        />
      </label>
      <button
        disabled={!ready || busy || !reference.trim() || !!receipt}
        onClick={() => void exchange()}
      >
        Record authorised exchange
      </button>
      {receipt && (
        <p>
          Exchange recorded <samp>{receipt}</samp>
        </p>
      )}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
