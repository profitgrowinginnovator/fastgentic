import React, { useEffect, useRef, useState } from "react";

export function FundingReview({ gift, revision, invoke }) {
  const [finding, setFinding] = useState(
    gift ? "gifted_deposit" : "missing_certificate",
  );
  const [document, setDocument] = useState(null),
    [message, setMessage] = useState(""),
    [busy, setBusy] = useState(false);
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function review(approve) {
    if (active.current) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setMessage("");
    const args = { revision, finding };
    try {
      if (approve) {
        if (!document || document.disposition !== "requires_review")
          throw Error("Read evidence first");
        const { version, digest, attestation } = document;
        const result = await invoke(
          gift ? "clear_gift" : "clear_finding",
          { ...args, version, digest, attestation },
          controller.signal,
        );
        if (
          result.row.attestation !== attestation ||
          result.row.finding !== finding
        )
          throw Error("Invalid receipt");
        if (!controller.signal.aborted) {
          setMessage("Decision recorded · " + result.receipt);
          setDocument({ ...document, disposition: "cleared" });
        }
      } else {
        setDocument(null);
        const support = await invoke(
          gift ? "read_gift_support" : "read_legal_support",
          args,
          controller.signal,
        );
        if (
          support.row.finding !== finding ||
          support.row.revision !== revision
        )
          throw Error("Stale review");
        if (!controller.signal.aborted) setDocument(support.row);
      }
    } catch {
      if (!controller.signal.aborted) {
        setDocument(null);
        setMessage(
          "Evidence unavailable or changed. Check the accepted revision and reload its review evidence.",
        );
      }
    } finally {
      active.current = null;
      if (!controller.signal.aborted) setBusy(false);
    }
  }
  return (
    <section aria-label="Funding review">
      <fieldset disabled={busy}>
        <legend>Funding review</legend>
        <label>
          Finding
          <select
            value={finding}
            onChange={(e) => {
              setFinding(e.target.value);
              setDocument(null);
              setMessage("");
            }}
          >
            {gift ? (
              <option value="gifted_deposit">Gifted deposit</option>
            ) : (
              <>
                <option value="missing_certificate">
                  Extension certificate
                </option>
                <option value="covenant_consent">Covenant consent</option>
              </>
            )}
          </select>
        </label>
        <button onClick={() => void review(false)}>Read review evidence</button>
        {document && (
          <>
            <p>{document.summary}</p>
            <p>
              Requirement {document.document} · version {document.version} ·{" "}
              {document.disposition}
            </p>
            <button
              disabled={document.disposition !== "requires_review"}
              onClick={() => void review(true)}
            >
              Approve this finding
            </button>
          </>
        )}
      </fieldset>
      {message && <p role="status">{message}</p>}
    </section>
  );
}
