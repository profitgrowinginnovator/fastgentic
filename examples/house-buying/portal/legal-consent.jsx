import { isExecutionId } from "../coordinator/execution-id.mjs";
import {
  readinessMessage,
  recipient,
} from "../coordinator/readiness-message.mjs";
import React, { useEffect, useState, useRef } from "react";
import { consentMessage } from "../coordinator/consent-message.mjs";

export function LegalConsent({ session, record, agreed }) {
  const [file, setFile] = useState(null),
    [key, setKey] = useState(null),
    [request, setRequest] = useState(null),
    [download, setDownload] = useState(null),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  useEffect(
    () => () => {
      if (download) URL.revokeObjectURL(download);
    },
    [download],
  );
  const role = { buyer_firm: "buyer", seller_firm: "seller" }[session.actor];
  if (!role || record.stage !== "pre_exchange") return null;
  async function act(sign) {
    setBusy(true);
    setError("");
    setDownload(null);
    try {
      let q = request;
      if (!sign) {
        if (!file || file.size > 2048) throw Error();
        q = JSON.parse(await file.text());
      }
      if (
        !q ||
        q.role !== role ||
        q.actor !== role + "-lawyer" ||
        q.audience !== "coordinator" ||
        q.case_id !== record.case_id ||
        q.revision !== record.revision ||
        !Number.isSafeInteger(agreed) ||
        !agreed ||
        q.due_day !== agreed ||
        (q.proposal_id !== undefined &&
          !isExecutionId(q.proposal_id)) ||
        !/^[0-9a-f]{64}$/.test(q.dossier)
      )
        throw Error();
      if (!sign) {
        if (mounted.current) setRequest(q);
        return;
      }
      if (!key || key.size > 256) throw Error();
      const signingKey = await crypto.subtle.importKey(
        "pkcs8",
        await key.arrayBuffer(),
        { name: "Ed25519" },
        false,
        ["sign"],
      );
      const v = {
        role,
        actor: q.actor,
        audience: "coordinator",
        case_id: q.case_id,
        revision: q.revision,
        due_day: agreed,
        dossier: q.dossier,
        event: crypto.randomUUID(),
        expiry: Date.now() + 300000,
      };
      const sig = await crypto.subtle.sign(
        "Ed25519",
        signingKey,
        new TextEncoder().encode(consentMessage(v)),
      );
      const signed = {
        ...v,
        signature: btoa(String.fromCharCode(...new Uint8Array(sig))),
      };
      if (q.proposal_id) {
        const encode = (bytes) =>
          Array.from(new Uint8Array(bytes), (b) =>
            b.toString(16).padStart(2, "0"),
          ).join("");
        const commitment = encode(
          await crypto.subtle.digest(
            "SHA-256",
            new TextEncoder().encode(consentMessage(v)),
          ),
        );
        const document = readinessMessage(v, q.proposal_id, commitment);
        const signature = encode(
          await crypto.subtle.sign(
            "Ed25519",
            signingKey,
            new TextEncoder().encode(document),
          ),
        );
        signed.peer_readiness = { document, signature };
      }
      if (mounted.current)
        setDownload(
          URL.createObjectURL(
            new Blob([JSON.stringify(signed)], { type: "application/json" }),
          ),
        );
    } catch {
      if (mounted.current) {
        setRequest(null);
        setError(
          "Check the firm, case revision, agreed date and personal signing key.",
        );
      }
    } finally {
      if (mounted.current) setBusy(false);
    }
  }
  return (
    <section aria-label="Legal authority">
      <h3>Authorise exchange</h3>
      {!agreed ? (
        <p>Both clients must agree a completion day first.</p>
      ) : (
        <>
          <label>
            Firm approval request
            <input
              type="file"
              accept=".json"
              onChange={(e) => {
                setFile(e.target.files[0]);
                setRequest(null);
                setDownload(null);
              }}
            />
          </label>
          <button disabled={busy || !file} onClick={() => void act(false)}>
            Inspect approval request
          </button>
          {request && (
            <>
              <p>
                Case {record.case_id} · offer revision {record.revision} ·
                agreed day {agreed}
              </p>
              <p>
                Firm dossier SHA-256 <samp>{request.dossier}</samp>
              </p>
              {request.proposal_id && (
                <p>
                  Your signature also shares readiness for this offer and day
                  with {recipient(role)}. Your private dossier stays with your
                  firm and the coordinator.
                </p>
              )}
              <label>
                Conveyancer signing key
                <input
                  type="file"
                  accept=".pk8"
                  onChange={(e) => {
                    setKey(e.target.files[0]);
                    setDownload(null);
                  }}
                />
              </label>
            </>
          )}
        </>
      )}
      <button
        disabled={busy || !agreed || !request || !key}
        onClick={() => void act(true)}
      >
        Sign exchange authority
      </button>
      {download && (
        <a href={download} download={role + "-exchange-authority.json"}>
          Download signed authority
        </a>
      )}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
