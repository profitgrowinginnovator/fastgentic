import React, { useEffect, useRef, useState } from "react";
export function GiftConsent({ session }) {
  const [pending, setPending] = useState(null),
    [receipt, setReceipt] = useState(""),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function run(capability) {
    if (active.current) return;
    const ctl = new AbortController();
    active.current = ctl;
    setBusy(true);
    setError("");
    setReceipt("");
    try {
      const input = { case_id: "FG-CONV-001", revision: 1 };
      if (capability !== "gift_request") input.digest = pending.digest;
      const r = await session.client.invoke(
        { application: "buyerfunding", capability, input },
        ctl.signal,
      );
      if (r.status !== "completed")
        throw Error(
          "Refresh the request to check whether the declaration can still be shared.",
        );
      const row = JSON.parse(r.output_json);
      if (
        row.case_id !== input.case_id ||
        row.revision !== input.revision ||
        !/^[a-f0-9]{64}$/.test(row.digest) ||
        (input.digest && input.digest !== row.digest)
      )
        throw Error("Gift request receipt mismatch");
      setPending(row);
      if (capability !== "gift_request") setReceipt(r.execution);
    } catch (e) {
      if (!ctl.signal.aborted) {
        setError(e.message);
        setPending(null);
      }
    } finally {
      if (!ctl.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return (
    <section aria-label="Assistant document request">
      <h2>Assistant document request</h2>
      <button disabled={busy} onClick={() => run("gift_request")}>
        Check gift declaration request
      </button>
      {pending && (
        <>
          <p>
            Gifted-deposit declaration · offer revision {pending.revision} ·{" "}
            {pending.state}
          </p>
          <p>
            Document SHA-256 <code>{pending.digest}</code>
          </p>
          {["proposed", "revoked", "expired"].includes(pending.state) && (
            <>
              <p>
                Allow your assigned assistant five minutes to submit this
                fictional declaration to your buyer conveyancer for review.
              </p>
              <button disabled={busy} onClick={() => run("approve_gift_share")}>
                Allow this declaration to be shared
              </button>
            </>
          )}
          {["approved", "proposed"].includes(pending.state) && (
            <button disabled={busy} onClick={() => run("revoke_gift_share")}>
              Revoke sharing
            </button>
          )}
        </>
      )}
      {receipt && <p role="status">Consent receipt · {receipt}</p>}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
