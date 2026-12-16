// The signed adapter sends only the tool result visible to the current MCP session.
import React, { useState, useEffect } from "react";
import { createRoot } from "react-dom/client";
import { FastgenticOfferComparison } from "../../sdk/packages/react/dist/comparison.js";
import { FastgenticDateNegotiator } from "../../sdk/packages/react/dist/dates.js";
import { FastgenticSignedPresentation } from "../../sdk/packages/react/dist/presentation.js";
const main = document.querySelector("main");
const view = JSON.parse(
  new TextDecoder().decode(
    Uint8Array.from(main.dataset.view.match(/../g), (byte) =>
      parseInt(byte, 16),
    ),
  ),
);
const send = (message) =>
  parent.postMessage({ jsonrpc: "2.0", ...message }, "*");
function Catalogue() {
  const [result, setResult] = useState(null),
    [notice, setNotice] = useState("");
  const signedTree = view.profile === "fastgentic.signed-presentation@1";
  const pending = React.useRef(false);
  const [suggestedDay, setSuggestedDay] = useState(0);
  useEffect(() => {
    let initialized = false;
    const receive = (event) => {
      const msg = event.data;
      if (event.source !== parent || msg?.jsonrpc !== "2.0") return;
      if (msg.id === 1 && msg.result?.protocolVersion === "2026-01-26") {
        initialized = true;
        send({ method: "ui/notifications/initialized" });
      } else if (
        msg.method === "ui/notifications/tool-result" &&
        (!signedTree || initialized)
      ) {
        setResult(msg.params);
        setNotice("");
        pending.current = false;
      } else if (msg.id === 2 && pending.current) {
        if (msg.result?.structuredContent?.day === pending.current) {
          setSuggestedDay(pending.current);
          setNotice("Suggestion sent for human review.");
        } else
          setNotice("Refresh the current instruction before trying again.");
        // Another action requires refreshed server-side session metadata.
      }
    };
    window.addEventListener("message", receive);
    send({
      id: 1,
      method: "ui/initialize",
      params: {
        protocolVersion: "2026-01-26",
        appInfo: { name: "Fastgentic catalogue", version: "1" },
        appCapabilities: {},
      },
    });
    return () => window.removeEventListener("message", receive);
  }, [signedTree]);
  if (!result) return null;
  const record = result.structuredContent;
  if (result.isError || !record) return <p role="alert">Record unavailable.</p>;
  if (signedTree) {
    return (
      <FastgenticSignedPresentation
        spec={record.presentation?.spec}
        patches={record.presentation?.patches}
      />
    );
  }
  if (view.spec.component === "OfferComparison@1") {
    const version = (prefix) => ({
      revision: record[prefix + "_revision"],
      values: { price_pence: record[prefix + "_price"] },
    });
    return (
      <FastgenticOfferComparison
        spec={view.spec}
        accepted={version("accepted")}
        proposed={version("proposed")}
      />
    );
  }
  const suggest = (day) => {
    if (
      pending.current ||
      !Number.isInteger(day) ||
      day < 1 ||
      day > 365 ||
      !result._meta?.session
    ) {
      setNotice("Choose a case day from 1 to 365.");
      return;
    }
    pending.current = day;
    setNotice("Sending suggestion…");
    send({
      id: 2,
      method: "tools/call",
      params: {
        name: view.action,
        arguments: {
          day,
          sequence: record.sequence + 1,
          revision: record.revision,
        },
        _meta: {
          "fastgentic/action": {
            session: result._meta.session,
            revision: result._meta.revision,
          },
        },
      },
    });
  };
  return (
    <>
      <FastgenticDateNegotiator
        spec={view.spec}
        record={{ ...record, suggested_day: suggestedDay, agreed_day: 0 }}
        busy={Boolean(pending.current)}
        onSuggest={suggest}
      />
      <p role="status">{notice}</p>
    </>
  );
}
createRoot(main).render(<Catalogue />);
