// Transient protocol telemetry. Never record headers, bodies, arguments or model reasoning.
import { randomUUID } from "node:crypto";
import { appendFileSync, existsSync, statSync } from "node:fs";
const methods = new Set([
  "initialize",
  "notifications/initialized",
  "tools/list",
  "tools/call",
  "resources/list",
  "resources/read",
  "SendMessage",
  "GetTask",
  "CancelTask",
  "message/send",
  "tasks/get",
  "tasks/cancel",
]);
export function auditedFetch({ origin, protocol, fetchImpl = fetch, record }) {
  const peer = new URL(origin);
  if (
    peer.origin !== origin ||
    peer.username ||
    peer.password ||
    !["MCP", "A2A", "AG-UI", "HTTP"].includes(protocol)
  )
    throw Error("Invalid audit peer");
  return async (input, init) => {
    const url = new URL(input instanceof Request ? input.url : String(input));
    if (url.origin !== origin || url.username || url.password)
      throw Error("Unapproved audit peer");
    const start = performance.now(),
      headers = new Headers(init?.headers);
    let method =
        url.pathname === "/.well-known/agent-card.json"
          ? "agent-card"
          : "Unavailable",
      execution = null;
    if (
      typeof init?.body === "string" &&
      Buffer.byteLength(init.body) <= 16384
    ) {
      try {
        const body = JSON.parse(init.body);
        if (methods.has(body.method)) method = body.method;
        const candidate = body.params?.message?.messageId ?? body.params?.id;
        if (typeof candidate === "string")
          execution =
            candidate.match(
              /^(local-\d+-\d+|child-[a-f0-9]{64})(?:$|[-:])/u,
            )?.[1] ?? null;
      } catch {
        /* Malformed business input is validated by its receiving protocol adapter. */
      }
    }
    let response;
    try {
      response = await fetchImpl(input, { ...init, redirect: "error" });
    } catch (error) {
      await record({
        id: randomUUID(),
        protocol,
        version: "Unavailable",
        method,
        peer: origin,
        execution,
        status: null,
        duration_ms: Math.round((performance.now() - start) * 1000) / 1000,
      });
      throw error;
    }
    const version =
      response.headers.get("A2A-Version") ??
      headers.get("A2A-Version") ??
      response.headers.get("MCP-Protocol-Version") ??
      headers.get("MCP-Protocol-Version") ??
      "Unavailable";
    await record({
      id: randomUUID(),
      protocol,
      version: /^[A-Za-z0-9_. -]{1,64}$/.test(version)
        ? version
        : "Unavailable",
      method,
      peer: origin,
      execution,
      status: response.status,
      duration_ms: Math.round((performance.now() - start) * 1000) / 1000,
    });
    return response;
  };
}
export function protocolRecorder(file = process.env.FASTGENTIC_PROTOCOL_AUDIT) {
  if (!file) return null;
  return async (event) => {
    if (existsSync(file) && statSync(file).size > 1048576)
      throw Error("Protocol audit exceeded its bounded session budget");
    appendFileSync(file, JSON.stringify(event) + "\n", { mode: 0o600 });
  };
}
