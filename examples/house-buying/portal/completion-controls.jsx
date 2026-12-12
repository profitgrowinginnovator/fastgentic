import React, { useRef, useState, useEffect } from "react";
import { FastgenticDynamicForm } from "@fastgentic/react";
const steps = [
  {
    route: "date_reached",
    stage: "exchanged",
    title: "Demo completion clock",
    label: "Current case day",
    button: "Advance demo case day",
  },
  {
    route: "confirm_funds",
    stage: "exchanged",
    title: "Funds verification",
    label: "Independent payment reference",
    button: "Confirm receipt of funds",
    proof: "confirmed_funds",
  },
  {
    route: "complete",
    stage: "exchanged",
    title: "Completion",
    label: "Completion reference",
    button: "Record completion",
    proof: "completed",
  },
  {
    route: "register",
    stage: "completed",
    title: "Title registration",
    label: "Registration reference",
    button: "Record title registration",
    proof: "registered",
  },
];
export function CompletionControls({ session, record, refresh }) {
  const [message, setMessage] = useState(""),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function apply(step, reference) {
    if (active.current || record.stage !== step.stage) return;
    const c = new AbortController();
    active.current = c;
    setBusy(true);
    setError("");
    setMessage("");
    try {
      const input = { case_id: record.case_id, revision: record.revision };
      if (step.route === "date_reached") {
        if (!/^[1-9][0-9]{0,4}$/.test(reference) || Number(reference) > 36500)
          throw Error();
        input.clock_day = Number(reference);
      } else {
        const bytes = new TextEncoder().encode(
          JSON.stringify([
            "fastgentic.completion.v1",
            step.route,
            record.case_id,
            record.revision,
            reference,
          ]),
        );
        input.evidence = Array.from(
          new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)),
          (x) => x.toString(16).padStart(2, "0"),
        ).join("");
      }
      const r = await session.client.invoke(
        { application: "coordinator", capability: step.route, input },
        c.signal,
      );
      if (r.status !== "completed") throw Error();
      const out = JSON.parse(r.output_json);
      if (
        out.case_id !== input.case_id ||
        out.revision !== input.revision ||
        (step.proof
          ? (out.event ?? out.kind) !== step.proof ||
            out.evidence !== input.evidence
          : !Number.isSafeInteger(out.due_day) || out.due_day > input.clock_day)
      )
        throw Error();
      if (!c.signal.aborted) {
        setMessage(step.title + " recorded · " + r.execution);
        await refresh();
      }
    } catch {
      if (!c.signal.aborted)
        setError(
          "The signed coordinator could not confirm this action. Check the agreed date, independent funds verification and any payment holds.",
        );
    } finally {
      if (!c.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return (
    <>
      {steps
        .filter(
          (s) =>
            s.stage === record.stage &&
            session.routes.includes("coordinator." + s.route),
        )
        .map((s) => (
          <FastgenticDynamicForm
            key={record.revision + s.route}
            spec={{
              component: "DynamicForm@1",
              title: s.title,
              action: s.route,
              submitLabel: s.button,
              fields: [
                {
                  id: "reference",
                  type: "text",
                  label: s.label,
                  maxLength: 120,
                },
              ],
            }}
            initial={{}}
            busy={busy}
            commands={{
              [s.route]: ({ reference }) => apply(s, reference.trim()),
            }}
          />
        ))}
      <PaymentSafety session={session} record={record} refresh={refresh} />
      {message && <p role="status">{message}</p>}
      {error && <p role="alert">{error}</p>}
    </>
  );
}

function PaymentSafety({ session, record, refresh }) {
  const [busy, setBusy] = useState(false),
    [message, setMessage] = useState(""),
    [error, setError] = useState("");
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function apply(route, values) {
    if (active.current) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setError("");
    setMessage("");
    try {
      const digest = async (value) =>
        Array.from(
          new Uint8Array(
            await crypto.subtle.digest(
              "SHA-256",
              new TextEncoder().encode(value),
            ),
          ),
          (b) => b.toString(16).padStart(2, "0"),
        ).join("");
      const input = {
        case_id: record.case_id,
        revision: record.revision,
        alert: await digest(values.alert.trim()),
      };
      if (route === "verify_payee")
        input.verification = await digest(values.verification.trim());
      const receipt = await session.client.invoke(
        { application: "coordinator", capability: route, input },
        controller.signal,
      );
      if (receipt.status !== "completed") throw Error();
      const result = JSON.parse(receipt.output_json);
      if (
        result.case_id !== input.case_id ||
        result.revision !== input.revision ||
        result.alert !== input.alert ||
        (route === "verify_payee" && result.verification !== input.verification)
      )
        throw Error();
      if (!controller.signal.aborted) {
        setMessage(
          (route === "report_fraud"
            ? "Payment hold"
            : "Independent verification") +
            " recorded · " +
            receipt.execution,
        );
        await refresh();
      }
    } catch {
      if (!controller.signal.aborted)
        setError(
          "The signed coordinator could not confirm payment safety. Completion remains subject to its persisted checks.",
        );
    } finally {
      if (!controller.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return (
    <>
      {["report_fraud", "verify_payee"]
        .filter(
          (route) =>
            record.stage === "exchanged" &&
            session.routes.includes("coordinator." + route),
        )
        .map((route) => (
          <FastgenticDynamicForm
            key={route + record.revision}
            spec={{
              component: "DynamicForm@1",
              title:
                route === "report_fraud"
                  ? "Suspicious payment change"
                  : "Independent payee verification",
              action: route,
              submitLabel:
                route === "report_fraud"
                  ? "Freeze completion"
                  : "Verify payment change",
              fields: [
                {
                  id: "alert",
                  type: "text",
                  label: "Suspicious change reference",
                  maxLength: 120,
                },
                ...(route === "verify_payee"
                  ? [
                      {
                        id: "verification",
                        type: "text",
                        label: "Independent callback reference",
                        maxLength: 120,
                      },
                    ]
                  : []),
              ],
            }}
            initial={{}}
            busy={busy}
            commands={{ [route]: (values) => apply(route, values) }}
          />
        ))}
      {message && <p role="status">{message}</p>}
      {error && <p role="alert">{error}</p>}
    </>
  );
}
