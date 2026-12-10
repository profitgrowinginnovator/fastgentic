import React, { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { FastgenticClient } from "@fastgentic/client";
import { FastgenticRecordDetail } from "@fastgentic/react";
import { Legal } from "./legal.jsx";
import { Funding } from "./funding.jsx";
import { Enquiry } from "./enquiry.jsx";
import view from "./case-view.json";

const roles = {
  notify: "Case notification adapter",
  peer: "Independent conveyancer",
  reviewer: "Buyer conveyancer",
  engine: "Case operator",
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
    const response = await fetch("/local-access-token", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: "Bearer " + credential,
      },
      body: "{}",
      signal: AbortSignal.timeout(10000),
      cache: "no-store",
    });
    if (!response.ok || closed) throw Error("Invalid credential");
    const data = await response.json();
    token = data.access_token;
    until = Date.now() + (data.expires_in - 2) * 1000;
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
      const input =
        capability === "create_case"
          ? {
              case_id,
              title: "DEMO-0001",
              address: "18 Willow Avenue, fictional Surrey",
              price_pence: 62500000,
            }
          : { case_id };
      let r = await session.client.invoke(
        { application: "coordinator", capability, input },
        controller.signal,
      );
      for (let i = 0; r.status === "runnable" && i < 8; i++)
        r = await session.client.resume(r.execution, controller.signal);
      if (r.status !== "completed") throw Error("Incomplete");
      if (capability === "create_case") {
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
      <p>{roles[session.actor]}</p>
      <h1>18 Willow Avenue</h1>
      <p>Freehold sale · Surrey</p>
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
          <FastgenticRecordDetail spec={view} record={record} />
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
    [busy, setBusy] = useState(false);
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
      <header>
        <strong>Willow Avenue</strong>
        <span>Fictional case</span>
        {session && <button onClick={() => void signOut()}>Sign out</button>}
      </header>
      <main>
        {session ? (
          ["notify", "peer"].includes(session.actor) ||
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
          <form onSubmit={signIn}>
            <h1>Case workspace</h1>
            <label htmlFor="credential">Role credential</label>
            <input
              autoComplete="off"
              required
              id="credential"
              type="password"
            />
            <button disabled={busy}>Open workspace</button>
          </form>
        )}
        {error && <p role="alert">{error}</p>}
      </main>
    </>
  );
}
createRoot(document.getElementById("root")).render(<App />);
