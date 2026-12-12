import React, { useEffect, useRef, useState } from "react";
import {
  clientActors,
  instructionMessage,
} from "../coordinator/instruction-message.mjs";
export function ClientInstruction({ session, record }) {
  const [first, setFirst] = useState(""),
    [last, setLast] = useState(""),
    [key, setKey] = useState(null),
    [file, setFile] = useState(null),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const active = useRef(true);
  useEffect(() => {
    active.current = true;
    return () => {
      active.current = false;
    };
  }, []);
  useEffect(
    () => () => {
      if (file) URL.revokeObjectURL(file);
    },
    [file],
  );
  const role = session.actor;
  if (
    !Object.hasOwn(clientActors, role) ||
    record.instructed === 2 ||
    record.stage !== "pre_exchange"
  )
    return null;
  async function sign(e) {
    e.preventDefault();
    setBusy(true);
    setError("");
    setFile(null);
    try {
      const earliest = Number(first),
        latest = Number(last);
      if (
        !key ||
        key.size > 256 ||
        !Number.isSafeInteger(earliest) ||
        !Number.isSafeInteger(latest) ||
        earliest < 1 ||
        latest < earliest ||
        latest > 36500
      )
        throw Error();
      const k = await crypto.subtle.importKey(
        "pkcs8",
        await key.arrayBuffer(),
        { name: "Ed25519" },
        false,
        ["sign"],
      );
      const v = {
        role,
        case_id: record.case_id,
        actor: clientActors[role],
        decision: "instruct",
        earliest,
        latest,
        expiry: Date.now() + 300000,
      };
      const sig = await crypto.subtle.sign(
        "Ed25519",
        k,
        new TextEncoder().encode(instructionMessage(v)),
      );
      if (active.current)
        setFile(
          URL.createObjectURL(
            new Blob(
              [
                JSON.stringify({
                  ...v,
                  signature: btoa(String.fromCharCode(...new Uint8Array(sig))),
                }),
              ],
              { type: "application/json" },
            ),
          ),
        );
    } catch {
      if (active.current)
        setError(
          "Check the availability window and choose your personal signing key.",
        );
    } finally {
      if (active.current) setBusy(false);
    }
  }
  return (
    <section aria-label="Client instructions">
      <h2>Instruct your conveyancer</h2>
      <form onSubmit={sign} onChange={() => setFile(null)}>
        <label>
          Earliest available case day
          <input
            required
            min="1"
            max="36500"
            type="number"
            value={first}
            onChange={(e) => setFirst(e.target.value)}
          />
        </label>
        <label>
          Latest available case day
          <input
            required
            min={first || 1}
            max="36500"
            type="number"
            value={last}
            onChange={(e) => setLast(e.target.value)}
          />
        </label>
        <label>
          Client instruction key
          <input
            required
            type="file"
            accept=".pk8"
            onChange={(e) => setKey(e.target.files[0])}
          />
        </label>
        <button disabled={busy || !first || !last || !key}>
          Sign client instructions
        </button>
      </form>
      {file && (
        <>
          <p>
            Save this file in the visitor’s instructions folder. The coordinator
            verifies it before recording your availability.
          </p>
          <a href={file} download={role + "-instruction.json"}>
            Download signed instructions
          </a>
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
