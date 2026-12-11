import { showcaseCatalogue } from "./showcase-catalogue.mjs";
import { GiftConsent } from "./gift-consent.jsx";
import { ClientDate } from "./client-date.jsx";
import { ClientPrice } from "./client-price.jsx";
import house from "./willow-avenue.jpg";
import { CompletionControls } from "./completion-controls.jsx";
import { Settlement } from "./settlement.jsx";
import { ExchangeControl } from "./exchange-control.jsx";
import React, { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { FastgenticClient } from "@fastgentic/client";
import { Portfolio } from "./portfolio.jsx";
import timeline from "./timeline.json";
import {
  FastgenticProcessTimeline,
  FastgenticMilestoneSummary,
  FastgenticStatusSummary,
  FastgenticRecordDetail,
} from "@fastgentic/react";
import { ClientInstruction } from "./client-instruction.jsx";
import { CaseUpdates } from "./case-updates.jsx";
import { Dates } from "./dates.jsx";
import { Advice } from "./advice.jsx";
import { OfferDecision } from "./offer-decision.jsx";
import { Legal } from "./legal.jsx";
import { Funding } from "./funding.jsx";
import { Enquiry } from "./enquiry.jsx";
import view from "./case-view.json";

const roles = {
  notify: "Case notification adapter",
  peer: "Independent conveyancer",
  reviewer: "Buyer conveyancer",
  relief: "Second buyer conveyancer",
  engine: "Case operator",
  coordinator: "Exchange coordinator",
  settlement_clerk: "Settlement clerk",
  clock: "Demo completion clock",
  aml_specialist: "Gift review specialist",
  funding_officer: "Buyer funding verifier",
  funds_verifier: "Independent funds verifier",
  risk_officer: "Payment risk officer",
  independent_verifier: "Independent payee verifier",
  registrar: "Title registrar",
  buyer: "Buyer",
  seller: "Seller",
  buyer_firm: "Buyer conveyancer",
  seller_firm: "Seller conveyancer",
  estate_agent: "Estate agent",
};
const case_id = "FG-CONV-001";
function access(credential) {
  let token,
    until = 0,
    closed = false;
  const getAccessToken = async () => {
    if (closed) throw Error("Signed out");
    if (token && Date.now() < until) return token;
    const requestedAt = Date.now();
    const response = await fetch("/local-access-token", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: "Bearer " + credential,
      },
      body: "{}",
      signal: AbortSignal.timeout(30000),
      cache: "no-store",
    });
    if (!response.ok || closed) throw Error("Invalid credential");
    const data = await response.json();
    token = data.access_token;
    until = requestedAt + (data.expires_in - 2) * 1000;
    return token;
  };
  const client = new FastgenticClient({
    endpoint: location.origin,
    allowLocalHttp: true,
    getAccessToken,
  });
  return {
    client,
    close: () => {
      closed = true;
      credential = "";
      token = undefined;
    },
  };
}
function Case({ session }) {
  const [handover, setHandover] = useState(""),
    [released, setReleased] = useState(null);
  const [record, setRecord] = useState(null),
    [id, setId] = useState(""),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function act(capability) {
    if (active.current) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setError("");
    try {
      let evidence;
      if (capability === "release_keys") {
        if (
          !handover.trim() ||
          !record ||
          !["completed", "registered"].includes(record.stage)
        )
          throw Error("Incomplete handover");
        const confirmation = JSON.stringify([
          "fastgentic.key-handover.v1",
          case_id,
          record.revision,
          handover.trim(),
        ]);
        evidence = Array.from(
          new Uint8Array(
            await crypto.subtle.digest(
              "SHA-256",
              new TextEncoder().encode(confirmation),
            ),
          ),
          (b) => b.toString(16).padStart(2, "0"),
        ).join("");
      }
      const input =
        capability === "create_case"
          ? {
              case_id,
              title: "DEMO-0001",
              address: "18 Willow Avenue, fictional Surrey",
              price_pence: 62500000,
            }
          : capability === "release_keys"
            ? { case_id, revision: record.revision, evidence }
            : { case_id };
      let r = await session.client.invoke(
        { application: "coordinator", capability, input },
        controller.signal,
      );
      for (let i = 0; r.status === "runnable" && i < 8; i++)
        r = await session.client.resume(r.execution, controller.signal);
      if (r.status !== "completed") throw Error("Incomplete");
      if (capability === "release_keys") {
        const proof = JSON.parse(r.output_json);
        if (
          proof.case_id !== case_id ||
          proof.evidence !== evidence ||
          proof.revision !== record.revision ||
          proof.event !== "keys_released"
        )
          throw Error("Invalid handover receipt");
        if (!controller.signal.aborted) setReleased(r.execution);
      }
      if (capability === "create_case" || capability === "release_keys") {
        r = await session.client.invoke(
          {
            application: "coordinator",
            capability: "assigned_case",
            input: { case_id },
          },
          controller.signal,
        );
        if (r.status !== "completed") throw Error("Unavailable");
      }
      const value = JSON.parse(r.output_json);
      if (!controller.signal.aborted) {
        setRecord(value);
        setId(r.execution);
      }
    } catch {
      if (!controller.signal.aborted) {
        setRecord(null);
        setId("");
        setError(
          "No current record could be retrieved. Check that intake has been recorded, then refresh.",
        );
      }
    } finally {
      if (!controller.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return (
    <section aria-busy={busy}>
      <div className="property-summary">
        <div>
          <p>{roles[session.actor]}</p>
          <h1>18 Willow Avenue</h1>
          <p>Freehold sale · Surrey</p>
        </div>
        <img
          src={house}
          alt="Illustration of the fictional Willow Avenue house and garden"
        />
      </div>
      <div className="controls">
        {session.routes.includes("coordinator.create_case") && (
          <button disabled={busy} onClick={() => void act("create_case")}>
            Record accepted offer
          </button>
        )}
        <button disabled={busy} onClick={() => void act("assigned_case")}>
          Refresh case
        </button>
      </div>
      {busy && <p role="status">Checking the signed case record…</p>}
      {error && <p role="alert">{error}</p>}
      {record && (
        <>
          <FastgenticMilestoneSummary
            spec={{
              ...timeline,
              component: "MilestoneSummary@1",
              title: "Sale milestones",
            }}
            record={record}
          />
          {record.stage === "pre_exchange" &&
            [0, 1].includes(record.exchange_ready) && (
              <FastgenticStatusSummary
                spec={{
                  component: "StatusSummary@1",
                  title: "Exchange readiness",
                  states: [
                    { id: "1", label: "Ready for exchange" },
                    { id: "0", label: "Waiting for exchange requirements" },
                  ],
                }}
                value={String(record.exchange_ready)}
              />
            )}
          <FastgenticProcessTimeline spec={timeline} record={record} />
          <FastgenticRecordDetail spec={view} record={record} />
          {session.routes.includes("coordinator.exchange") && (
            <ExchangeControl
              session={session}
              record={record}
              refresh={() => act("assigned_case")}
            />
          )}
          {session.routes.includes("coordinator.reconcile") && (
            <Settlement
              key={record.revision}
              session={session}
              record={record}
            />
          )}
          <CompletionControls
            session={session}
            record={record}
            refresh={() => act("assigned_case")}
          />
          <ClientInstruction session={session} record={record} />
          {Number.isSafeInteger(record.sequence) && (
            <CaseUpdates
              session={session}
              caseId={case_id}
              sequence={record.sequence}
              onUpdate={(row, execution) => {
                setRecord((prev) =>
                  prev && prev.sequence > row.sequence ? prev : row,
                );
                setId(execution);
              }}
            />
          )}
          {session.routes.includes("coordinator.date_proposals") && (
            <Dates session={session} record={record} />
          )}
          {session.routes.includes(
            "coordinator." + session.actor + "_offer_request",
          ) && <OfferDecision session={session} accepted={record} />}
          {session.routes.includes("coordinator.release_keys") &&
            ["completed", "registered"].includes(record.stage) &&
            record.keys_released === 0 &&
            !released && (
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  void act("release_keys");
                }}
              >
                <label>
                  Key handover reference
                  <input
                    required
                    maxLength={128}
                    value={handover}
                    onChange={(e) => setHandover(e.target.value)}
                  />
                </label>
                <button disabled={busy || !handover.trim()}>
                  Record key handover
                </button>
              </form>
            )}
          {record.keys_released === 1 && !released && (
            <p>Key handover recorded</p>
          )}
          {released && (
            <p>
              Key handover recorded · <samp>{released}</samp>
            </p>
          )}
          <p>
            Receipt <code>{id}</code>
          </p>
        </>
      )}
    </section>
  );
}
function App() {
  const [session, setSession] = useState(null),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false),
    [autoplayState, setAutoplayState] = useState(null);
  const autoplay =
    document.querySelector('meta[name="fastgentic-demo-mode"]')?.content ===
      "synthetic-autoplay" &&
    typeof window.fastgenticDemoControl === "function";
  async function control(command) {
    try {
      setAutoplayState(await window.fastgenticDemoControl(command));
    } catch {
      setError(
        "Presenter control unavailable. Inspect the local tour before continuing.",
      );
    }
  }
  useEffect(() => {
    if (!autoplay) return;
    let closed = false;
    const timer = setInterval(() => {
      window.fastgenticDemoControl("status").then(
        (value) => {
          if (!closed) setAutoplayState(value);
        },
        () => {
          clearInterval(timer);
          if (!closed)
            setError(
              "Presenter control expired or unavailable. Inspect the local tour before continuing.",
            );
        },
      );
    }, 2000);
    return () => {
      closed = true;
      clearInterval(timer);
    };
  }, [autoplay]);
  async function signIn(e) {
    e.preventDefault();
    if (busy) return;
    const form = e.currentTarget;
    const credential = form.elements.credential.value.trim();
    form.reset();
    const auth = access(credential);
    setBusy(true);
    setError("");
    try {
      const actor = await auth.client.identity();
      if (!Object.hasOwn(roles, actor)) throw Error("Unknown role");
      const routes = await auth.client.discover();
      setSession({ ...auth, actor, routes });
    } catch {
      auth.close();
      setError("Sign-in failed. Use the credential issued for your role.");
    } finally {
      setBusy(false);
    }
  }
  async function signOut() {
    const old = session;
    setSession(null);
    sessionStorage.removeItem("fastgentic.buyerlegal.waiting.v1");
    setError("");
    setBusy(true);
    try {
      await old.client.logout();
    } catch {
      setError(
        "Local session cleared. Server sign-out could not be confirmed.",
      );
    } finally {
      old.close();
      setBusy(false);
    }
  }
  return (
    <>
      <a className="skip-link" href="#case-content">
        Skip to case workspace
      </a>
      <header>
        <strong>Willow Avenue</strong>
        <span>Synthetic demonstration</span>
        {autoplay && (
          <nav aria-label="Synthetic autoplay controls">
            <strong>Autoplay: synthetic participant actions</strong>
            <button onClick={() => void control("pause")}>
              Pause autoplay
            </button>
            <button onClick={() => void control("resume")}>
              Resume autoplay
            </button>
            <button onClick={() => void control("takeover")}>
              Take over a role
            </button>
            {autoplayState && <p role="status">{autoplayState.message}</p>}
            <p>
              To take over, pause and open the workspace in your own browser
              with the issued role credential.
            </p>
          </nav>
        )}
        {session && <button onClick={() => void signOut()}>Sign out</button>}
      </header>
      <main id="case-content" tabIndex={-1}>
        {session ? (
          session.routes.includes("estatefirm.browse_sales") ? (
            <Portfolio session={session} />
          ) : session.routes.some((r) =>
              ["buyerfirmadvice", "sellerfirmadvice"].includes(r.split(".")[0]),
            ) ? (
            <Advice session={session} />
          ) : ["notify", "peer"].includes(session.actor) ||
            session.routes.some((r) => r.startsWith("buyerlegal.")) ? (
            <Legal key={session.actor} session={session} />
          ) : session.routes.some((r) => r.startsWith("sellerfirm.")) ? (
            <Enquiry key={session.actor} session={session} />
          ) : session.routes.includes("buyerfunding.settlement_calculate") ? (
            <Funding key={session.actor} session={session} />
          ) : (
            <Case key={session.actor} session={session} />
          )
        ) : (
          <>
            <section aria-label="Guided conveyancing showcase">
              <h1>Buy a house. Experience the future of work.</h1>
              <p>
                {showcaseCatalogue.people.length} participant perspectives,{" "}
                {showcaseCatalogue.organisations.length} organisations,{" "}
                {showcaseCatalogue.workers.length} model-backed advisory roles,
                one fictional property transaction.
              </p>
              <img
                src={house}
                alt="The fictional Willow Avenue property"
                style={{ width: "100%", borderRadius: 12 }}
              />
              <p>
                Choose a role with its private credential. Start or resume the
                same durable case in the workspace links below. Buyer and seller
                decisions remain theirs to make.
              </p>
              <p>
                Demo only: synthetic identities and documents. Money transfers
                and registration are simulated. Autoplay actions, when run by
                the local presenter, are synthetic participant decisions.
              </p>
            </section>
            <form onSubmit={signIn}>
              <h2>Case workspace</h2>
              <label htmlFor="perspective">Choose a perspective</label>
              <select id="perspective">
                {showcaseCatalogue.people.map((role) => (
                  <option key={role}>{role}</option>
                ))}
              </select>
              <p>
                Use the credential issued for your chosen perspective. Each
                workspace verifies its own roles.
              </p>
              <label htmlFor="credential">Role credential</label>
              <input
                autoComplete="off"
                required
                id="credential"
                type="password"
              />
              <button disabled={busy}>Open workspace</button>
            </form>
          </>
        )}
        {session &&
          ["buyerfunding", "sellerfirm"].map(
            (application) =>
              session.routes.includes(application + ".instruct_estate") && (
                <ClientPrice
                  key={session.actor + application}
                  application={application}
                  session={session}
                />
              ),
          )}
        {session &&
          ["buyerfunding", "sellerfirm"].map(
            (application) =>
              session.routes.includes(
                application + ".share_completion_day",
              ) && (
                <ClientDate
                  key={session.actor + application}
                  session={session}
                  application={application}
                />
              ),
          )}
        {session?.routes.includes("buyerfunding.approve_gift_share") && (
          <GiftConsent session={session} key={session.actor} />
        )}
        {error && <p role="alert">{error}</p>}
      </main>
    </>
  );
}
createRoot(document.getElementById("root")).render(<App />);
