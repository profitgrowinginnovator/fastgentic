import React, { StrictMode, useCallback, useState } from "react";
import { createRoot } from "react-dom/client";
import {
  FastgenticAssistant,
  FastgenticWorkspace,
  FastgenticProvider,
} from "@fastgentic/react";

function NetworkDesk() {
  const [token, setToken] = useState("");
  const [consent, setConsent] = useState(false);
  const [reference, setReference] = useState("synthetic-42");
  const [node, setNode] = useState("edge-a");
  const getAccessToken = useCallback(async () => token, [token]);
  return (
    <main>
      <h1>Network desk</h1>
      <nav aria-label="Network desk">
        <a href="#network-assistant">Assistant</a>
        <a href="#topology-workspace">Topology workspace</a>
      </nav>
      <label>
        Local access token{" "}
        <input
          type="password"
          value={token}
          onChange={(e) => setToken(e.target.value)}
          autoComplete="off"
        />
      </label>
      <label>
        Network node{" "}
        <input value={node} onChange={(e) => setNode(e.target.value)} />
      </label>
      <FastgenticProvider
        endpoint={location.origin}
        allowLocalHttp
        getAccessToken={getAccessToken}
      >
        <div id="network-assistant" tabIndex={-1}>
          <FastgenticAssistant
            label="Look up node"
            request={() => ({
              threadId: "network",
              runId: crypto.randomUUID(),
              text: node,
            })}
          />
        </div>
        <div id="topology-workspace" tabIndex={-1}>
          <FastgenticWorkspace
            application="network"
            capability="topology"
            input={{ node }}
            recordSpec={{
              component: "RecordDetail@1",
              title: "Network incident assignment",
              fields: [
                { field: "node", label: "Network node", format: "text" },
                { field: "link", label: "Link status", format: "text" },
                {
                  field: "engineer",
                  label: "Assigned engineer",
                  format: "text",
                },
              ],
            }}
            label="Read topology record"
          />
        </div>
        <section aria-label="Customer onboarding">
          <h2>Customer onboarding</h2>
          <label>
            Application reference
            <input
              value={reference}
              onChange={(e) => setReference(e.target.value)}
            />
          </label>
          <label>
            <input
              type="checkbox"
              checked={consent}
              onChange={(e) => setConsent(e.target.checked)}
            />
            Consent received
          </label>
          <FastgenticWorkspace
            application="onboarding"
            capability="start"
            input={{ reference, consent }}
            label="Record onboarding"
          />
        </section>
      </FastgenticProvider>
    </main>
  );
}
createRoot(document.getElementById("root")).render(
  <StrictMode>
    <NetworkDesk />
  </StrictMode>,
);
