import React, { useState, useRef, useEffect } from "react";
import {
  FastgenticDynamicForm,
  FastgenticRecordDetail,
} from "@fastgentic/react";
const form = {
  component: "DynamicForm@1",
  title: "Property information",
  action: "save",
  submitLabel: "Submit property information",
  fields: [
    {
      id: "alterations",
      type: "choice",
      label: "Have alterations been made?",
      options: [
        { value: "yes", label: "Yes" },
        { value: "no", label: "No" },
        { value: "unknown", label: "Unknown" },
      ],
    },
    {
      id: "details",
      type: "text",
      label: "Property information notes",
      maxLength: 512,
    },
  ],
};
const detail = {
  component: "RecordDetail@1",
  title: "Seller disclosure",
  fields: [
    { field: "revision", label: "Disclosure revision", format: "integer" },
    { field: "alterations", label: "Alterations reported", format: "text" },
    { field: "details", label: "Seller notes", format: "text" },
  ],
};
export function Questionnaire({ session }) {
  const [record, setRecord] = useState(null),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function request(input) {
    if (active.current) return;
    const c = new AbortController();
    active.current = c;
    setBusy(true);
    setError("");
    try {
      const r = await session.client.invoke(
        {
          application: "sellerfirm",
          capability: input ? "submit_questionnaire" : "read_questionnaire",
          input: {
            case_id: "FG-CONV-001",
            ...(input ? { revision: record.revision, ...input } : {}),
          },
        },
        c.signal,
      );
      if (r.status !== "completed") throw Error();
      const row = JSON.parse(r.output_json);
      if (
        !Number.isSafeInteger(row.revision) ||
        row.revision < 0 ||
        row.case_id !== "FG-CONV-001"
      )
        throw Error();
      if (input && row.accepted !== 1) throw Error("Stale disclosure");
      if (!c.signal.aborted) setRecord({ ...row, receipt: r.execution });
    } catch {
      if (!c.signal.aborted)
        setError(
          "Could not confirm this revision. Refresh the questionnaire before submitting again.",
        );
    } finally {
      if (!c.signal.aborted) {
        setBusy(false);
        active.current = null;
      }
    }
  }
  return (
    <section aria-label="Property questionnaire" aria-busy={busy}>
      <h2>Property questionnaire</h2>
      <button disabled={busy} onClick={() => void request()}>
        Refresh questionnaire
      </button>
      {record && (
        <>
          {record.revision > 0 ? (
            <FastgenticRecordDetail spec={detail} record={record} />
          ) : (
            <p>No disclosure submitted.</p>
          )}
          {session.routes.includes("sellerfirm.submit_questionnaire") && (
            <FastgenticDynamicForm
              key={record.revision}
              spec={form}
              initial={{
                alterations: record.alterations,
                details: record.details,
              }}
              commands={{ save: (v) => void request(v) }}
              busy={busy}
            />
          )}
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
