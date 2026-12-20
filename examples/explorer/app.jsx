import React, { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { inspectEffects } from "@fastgentic/client";
import {
  FastgenticOperations,
  FastgenticExecutionGraph,
  FastgenticExecutionDetail,
  FastgenticTraceTimeline,
  FastgenticMetricsSummary,
  FastgenticArtifactInspector,
  FastgenticProtocolInspector,
} from "@fastgentic/react";
const spec = (component, title) => ({ component, title });
function App() {
  const [credential, setCredential] = useState(""),
    [token, setToken] = useState(null),
    [sources, setSources] = useState([]),
    [source, setSource] = useState("");
  const [graph, setGraph] = useState([]),
    [after, setAfter] = useState(null),
    [more, setMore] = useState(false),
    [selected, setSelected] = useState(null),
    [detail, setDetail] = useState(null),
    [telemetry, setTelemetry] = useState([]),
    [events, setEvents] = useState([]),
    [artifact, setArtifact] = useState(null),
    [controls, setControls] = useState([]),
    [restartResult, setRestartResult] = useState(null),
    [protocolAvailable, setProtocolAvailable] = useState(false),
    [protocolEvents, setProtocolEvents] = useState([]),
    [protocolMore, setProtocolMore] = useState(false),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false),
    [live, setLive] = useState(false),
    [samples, setSamples] = useState([]);
  const active = useRef(null),
    generation = useRef(0);
  const clear = () => {
    generation.current++;
    active.current?.abort();
    active.current = null;
    setGraph([]);
    setAfter(null);
    setMore(false);
    setSelected(null);
    setDetail(null);
    setTelemetry([]);
    setEvents([]);
    setArtifact(null);
    setRestartResult(null);
    setProtocolEvents([]);
    setProtocolMore(false);
    setError("");
    setSamples([]);
    setBusy(false);
  };
  async function post(path, data, signal, access = token) {
    const response = await fetch(path, {
      method: "POST",
      credentials: "omit",
      redirect: "error",
      cache: "no-store",
      signal,
      headers: {
        "content-type": "application/json",
        Authorization: "Bearer " + access,
      },
      body: JSON.stringify(data),
    });
    if (!response.ok)
      throw Error(
        "Inspection unavailable (" +
          response.status +
          "). Reauthenticate or refresh.",
      );
    return response.json();
  }
  async function login(e) {
    e.preventDefault();
    clear();
    setLive(false);
    setToken(null);
    setSources([]);
    try {
      const value = await post(
        "/sources",
        {},
        AbortSignal.timeout(30000),
        credential,
      );
      if (!Array.isArray(value.sources) || !value.sources.length)
        throw Error("No inspection sources available.");
      setSources(value.sources);
      setControls(value.controls ?? []);
      setProtocolAvailable(value.protocol_available === true);
      setSource(value.sources[0].id);
      setToken(credential);
      setCredential("");
    } catch (e) {
      setError(e.message);
    }
  }
  async function load(cursor = null) {
    active.current?.abort();
    const controller = new AbortController();
    active.current = controller;
    const current = ++generation.current,
      timer = setTimeout(() => controller.abort(), 120000),
      start = performance.now();
    setBusy(true);
    setError("");
    setDetail(null);
    setTelemetry([]);
    setEvents([]);
    setSelected(null);
    try {
      const value = await post(
        "/graph",
        { source, after: cursor },
        controller.signal,
      );
      if (controller.signal.aborted || generation.current !== current) return;
      if (
        value.schema_version !== 1 ||
        !Array.isArray(value.nodes) ||
        value.nodes.length > 16 ||
        typeof value.more !== "boolean"
      )
        throw Error("Invalid graph page.");
      if (sources.find((item) => item.id === source)?.artifact_available)
        void post(
          "/artifact",
          { source },
          AbortSignal.any([controller.signal, AbortSignal.timeout(30000)]),
        ).then(
          (metadata) => {
            if (generation.current === current && !controller.signal.aborted)
              setArtifact(metadata);
          },
          () => {
            if (generation.current === current) {
              setArtifact(null);
              setError("Signed definition unavailable. Refresh to retry.");
            }
          },
        );
      if (protocolAvailable)
        void post(
          "/protocol",
          {},
          AbortSignal.any([controller.signal, AbortSignal.timeout(30000)]),
        ).then(
          (value) => {
            if (generation.current === current && !controller.signal.aborted) {
              setProtocolEvents(value.events);
              setProtocolMore(value.more);
            }
          },
          () => {
            if (generation.current === current)
              setError("Protocol telemetry unavailable. Refresh to retry.");
          },
        );
      setGraph(value.nodes);
      setAfter(value.nodes.at(-1)?.id ?? null);
      setMore(value.more);
      setSamples((v) => [...v, performance.now() - start].slice(-120));
    } catch (e) {
      if (generation.current === current) {
        setGraph([]);
        setMore(false);
        setError(
          controller.signal.aborted
            ? "Inspection timed out. Refresh to retry."
            : e.message,
        );
        setLive(false);
      }
    } finally {
      clearTimeout(timer);
      if (generation.current === current) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  async function restart(target) {
    clear();
    setLive(false);
    setBusy(true);
    const current = generation.current;
    try {
      const result = await post(
        "/restart",
        { target },
        AbortSignal.timeout(60000),
      );
      if (generation.current === current) setRestartResult(result);
    } catch (error) {
      if (generation.current === current) setError(error.message);
    } finally {
      if (generation.current === current) setBusy(false);
    }
  }
  async function downloadDefinition() {
    const current = generation.current;
    try {
      const response = await fetch("/definition", {
        method: "POST",
        credentials: "omit",
        redirect: "error",
        cache: "no-store",
        signal: AbortSignal.timeout(30000),
        headers: {
          "content-type": "application/json",
          Authorization: "Bearer " + token,
        },
        body: JSON.stringify({ source }),
      });
      if (!response.ok)
        throw Error("Authorised definition download unavailable");
      const bytes = await response.arrayBuffer();
      const digest = Array.from(
        new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)),
        (b) => b.toString(16).padStart(2, "0"),
      ).join("");
      if (generation.current !== current) return;
      if (!artifact || digest !== artifact.definition_sha256)
        throw Error("Definition digest mismatch");
      const url = URL.createObjectURL(
        new Blob([bytes], { type: "application/json" }),
      );
      const link = document.createElement("a");
      link.href = url;
      link.download = source + ".definition.json";
      link.click();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
    } catch (error) {
      if (generation.current === current) setError(error.message);
    }
  }
  async function select(id) {
    active.current?.abort();
    const controller = new AbortController();
    active.current = controller;
    const current = ++generation.current,
      timer = setTimeout(() => controller.abort(), 120000);
    setLive(false);
    setSelected(id);
    setDetail(null);
    setTelemetry([]);
    setEvents([]);
    setError("");
    setBusy(true);
    try {
      const metadata = [];
      const value = await inspectEffects(
        async (q, s) => {
          const page = await post(
            "/effects",
            { source, execution: id, after: q.after ?? null },
            s,
          );
          for (const effect of page.effects ?? [])
            for (const [field, value] of Object.entries(effect.fields ?? {}))
              metadata.push({
                effect: effect.id,
                target: effect.target,
                field,
                value,
              });
          return page;
        },
        id,
        controller.signal,
      );
      const history = await post(
        "/events",
        { source, execution: id, after: null },
        controller.signal,
      );
      if (generation.current !== current || controller.signal.aborted) return;
      if (value.revision !== history.revision)
        throw Error(
          "Execution changed during inspection. Refresh to resynchronise.",
        );
      setDetail(value);
      setTelemetry(metadata);
      setEvents(history.events.map((e) => ({ ...e, timestamp: null })));
      if (history.more)
        setError(
          "Showing the first bounded event page. Additional events remain in the signed journal.",
        );
    } catch (e) {
      if (generation.current === current)
        setError(
          controller.signal.aborted
            ? "Inspection timed out. Refresh to retry."
            : e.message,
        );
    } finally {
      clearTimeout(timer);
      if (generation.current === current) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  const [operations, openOperations] = useState(false);
  const readOperations = React.useCallback(
    (op, execution, after, signal) =>
      post("/" + op, { source, execution, after }, signal, token),
    [source, token],
  );
  useEffect(() => {
    if (token && source && !operations) {
      clear();
      void load();
    }
    return () => active.current?.abort();
  }, [token, source, operations]);
  useEffect(() => {
    if (!live || !token || operations) return;
    let reads = 0;
    const timer = setInterval(() => {
      if (++reads > 120) {
        setLive(false);
        return;
      }
      if (!active.current) void load();
    }, 10000);
    return () => clearInterval(timer);
  }, [live, token, source, operations]);
  const sorted = [...samples].sort((a, b) => a - b),
    percent = (p) =>
      sorted.length ? sorted[Math.ceil(sorted.length * p) - 1] : null;
  const tokenFields = telemetry.filter(
    (item) =>
      ["/tokens/input", "/tokens/output"].includes(item.field) &&
      Number.isSafeInteger(item.value) &&
      item.value >= 0,
  );
  const tokenReceipts = new Set(tokenFields.map((item) => item.effect)).size;
  const tokenTotal =
    tokenReceipts > 0 && tokenFields.length === tokenReceipts * 2
      ? tokenFields.reduce((sum, item) => sum + item.value, 0)
      : null;
  if (operations && token)
    return (
      <FastgenticOperations
        key={source}
        source={sources.find((s) => s.id === source).label}
        read={readOperations}
        back={() => openOperations(false)}
      />
    );
  return (
    <main className="explorer">
      <h1>Fastgentic Explorer</h1>
      <p>
        Operator diagnostics · synthetic local demonstration. Read-only signed
        runtime projections.
      </p>
      {!token ? (
        <form onSubmit={login}>
          <label>
            Inspector credential{" "}
            <input
              type="password"
              value={credential}
              onChange={(e) => setCredential(e.target.value)}
              autoComplete="off"
              required
            />
          </label>
          <button>Open inspector</button>
        </form>
      ) : (
        <>
          <button
            onClick={() => {
              clear();
              setToken(null);
              setSources([]);
              setLive(false);
            }}
          >
            Sign out
          </button>
          <label>
            Inspection source{" "}
            <select
              aria-label="Inspection source"
              value={source}
              onChange={(e) => {
                clear();
                setSource(e.target.value);
              }}
            >
              {sources.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.label}
                </option>
              ))}
            </select>
          </label>
          <button disabled={busy} onClick={() => openOperations(true)}>
            Open operations
          </button>
          <button disabled={busy} onClick={() => load()}>
            Refresh and resynchronise
          </button>
          <button disabled={busy || !more} onClick={() => load(after)}>
            Next page
          </button>
          <label>
            <input
              type="checkbox"
              checked={live}
              onChange={(e) => setLive(e.target.checked)}
            />{" "}
            Poll authoritative state every 10 seconds (120-read budget)
          </label>
          <p role="status">
            {busy
              ? "Reading signed runtime data…"
              : live
                ? "Connected by bounded polling"
                : "Live polling paused"}
          </p>
          {controls.length > 0 && (
            <section aria-label="Disposable process controls">
              <h2>Developer controls</h2>
              <p>
                These controls SIGKILL and replace only this session's owned
                loopback gateways. An in-flight external effect may require
                reconciliation.
              </p>
              {controls.map((control) => (
                <button
                  key={control.id}
                  disabled={busy}
                  onClick={() => restart(control.id)}
                >
                  Crash and restart {control.label}
                </button>
              ))}
              {restartResult && (
                <p role="status">
                  Process replaced: {restartResult.pid_before} →{" "}
                  {restartResult.pid_after} · generation{" "}
                  {restartResult.generation}
                </p>
              )}
            </section>
          )}
          <FastgenticExecutionGraph
            spec={spec("ExecutionGraph@1", "Execution graph")}
            value={graph}
            onSelect={select}
          />
          {selected && (
            <>
              <p>Selected execution: {selected}</p>
              <dl>
                {(() => {
                  const node = graph.find((item) => item.id === selected);
                  return (
                    <>
                      <dt>Trace / correlation ID</dt>
                      <dd>{node?.trace ?? "Unavailable"}</dd>
                      <dt>Contract</dt>
                      <dd>{node?.contract ?? "Unavailable"}</dd>
                      <dt>Pending deadline (Unix milliseconds)</dt>
                      <dd>{node?.deadline ?? "Unavailable"}</dd>
                      <dt>Durable event cursor</dt>
                      <dd>{node?.event_cursor ?? "Unavailable"}</dd>
                      <dt>Runtime error code</dt>
                      <dd>{node?.error_code ?? "Unavailable"}</dd>
                      <dt>Runtime retryable flag</dt>
                      <dd>
                        {node?.error_retryable === undefined ||
                        node.error_retryable === null
                          ? "Unavailable"
                          : String(node.error_retryable)}
                      </dd>
                    </>
                  );
                })()}
              </dl>
              <p>
                Execution start/end timestamps, elapsed duration and queue depth
                are unavailable unless recorded by the runtime.
              </p>
              <p>
                Execution-pinned application SHA-256:{" "}
                {graph.find((node) => node.id === selected)
                  ?.application_digest ?? "Unavailable"}
              </p>
            </>
          )}
          {detail && (
            <FastgenticExecutionDetail
              spec={spec("ExecutionDetail@1", "Effect journal")}
              value={detail}
            />
          )}
          {telemetry.length > 0 && (
            <section aria-label="Authorised receipt metadata">
              <h3>Authorised receipt metadata</h3>
              <p>
                Persisted model identity, token receipts and versioned retrieval
                references. Generated text and reasoning are excluded. Provider
                version and monetary cost are unavailable unless separately
                recorded.
              </p>
              <dl>
                {telemetry.map((item) => (
                  <React.Fragment key={item.effect + item.field}>
                    <dt>
                      {item.target} · {item.field}
                    </dt>
                    <dd>{String(item.value)}</dd>
                  </React.Fragment>
                ))}
              </dl>
            </section>
          )}
          <FastgenticTraceTimeline
            spec={spec("TraceTimeline@1", "Durable events")}
            value={events}
          />
          {artifact &&
            (!selected ||
              artifact.application_digest ===
                graph.find((node) => node.id === selected)
                  ?.application_digest) && (
              <FastgenticArtifactInspector
                spec={spec("ArtifactInspector@1", "Signed application")}
                value={artifact}
                onDownload={downloadDefinition}
              />
            )}
          {artifact &&
            selected &&
            artifact.application_digest !==
              graph.find((node) => node.id === selected)
                ?.application_digest && (
              <p>
                The selected execution pins a different application artifact.
                Its canonical definition is unavailable in this configured
                source.
              </p>
            )}
          <FastgenticProtocolInspector
            spec={spec("ProtocolInspector@1", "Redacted protocol traffic")}
            value={protocolEvents}
          />
          {protocolMore && (
            <p>
              Showing the most recent 256 protocol events. Earlier events remain
              in the session audit.
            </p>
          )}
          <FastgenticMetricsSummary
            spec={spec("MetricsSummary@1", "Inspector timings")}
            value={[
              {
                name: "Graph read p50",
                unit: "ms",
                value: percent(0.5),
                samples: samples.length,
                source: "transient",
              },
              {
                name: "Graph read p95",
                unit: "ms",
                value: percent(0.95),
                samples: samples.length,
                source: "transient",
              },
              {
                name: "Recorded model input + output tokens",
                unit: "tokens",
                value: tokenTotal,
                samples: tokenTotal === null ? 0 : tokenReceipts,
                source: "persisted",
              },
              {
                name: "Model cost",
                unit: "GBP",
                value: null,
                samples: 0,
                source: "persisted",
              },
            ]}
          />
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </main>
  );
}
createRoot(document.getElementById("root")).render(<App />);
