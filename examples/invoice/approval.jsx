import React, { useState, useCallback } from "react";
import { createRoot } from "react-dom/client";
import {
  FastgenticProvider,
  FastgenticTaskActions,
  FastgenticExecutionStatus,
  useWorkspace,
} from "@fastgentic/react";
const spec = {
  component: "TaskActions@1",
  label: "Invoice approval check",
  items: [
    { action: "approved", label: "Check with approval" },
    { action: "missing", label: "Check missing approval" },
  ],
};
function InvoiceReview() {
  const { invoke, execution, busy, error } = useWorkspace();
  const submit = (approved) => void invoke("invoice", "validate", { approved });
  return (
    <>
      <FastgenticTaskActions
        spec={spec}
        busy={busy}
        commands={{
          approved: () => submit(true),
          missing: () => submit(false),
        }}
      />
      {error && (
        <p role="alert">
          Could not invoke the signed invoice check. Verify the gateway
          credential.
        </p>
      )}
      {execution && (
        <FastgenticExecutionStatus
          spec={{
            component: "ExecutionStatus@1",
            title: "Invoice check result",
          }}
          record={{
            execution: execution.execution,
            revision: execution.revision,
            status: execution.status,
          }}
        />
      )}
    </>
  );
}
function App() {
  const [token, setToken] = useState("");
  const access = useCallback(async () => token, [token]);
  return (
    <main>
      <h1>Supplier invoice approval</h1>
      <label>
        Local access token{" "}
        <input
          type="password"
          autoComplete="off"
          value={token}
          onChange={(e) => setToken(e.target.value)}
        />
      </label>
      <FastgenticProvider
        endpoint={location.origin}
        allowLocalHttp
        getAccessToken={access}
      >
        <InvoiceReview />
      </FastgenticProvider>
    </main>
  );
}
createRoot(document.getElementById("root")).render(<App />);
