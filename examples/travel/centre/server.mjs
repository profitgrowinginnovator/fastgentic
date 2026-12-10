import { createServer } from "node:http";
import { randomBytes } from "node:crypto";
import {
  existsSync,
  readFileSync,
  copyFileSync,
  mkdtempSync,
  mkdirSync,
  rmSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { once } from "node:events";
import {
  openSession,
  assets,
  travel,
  read,
  write,
  sha,
  native,
} from "../runtime.mjs";

process.umask(0o077);
const site = await openSession(
  resolve(process.argv[2] ?? join(assets, "pr-16/session")),
  "centre",
);
const bookmark = join(site.dir, "browser-case.json");
const manifest = read(join(site.dir, "execute.json"));
const route = manifest.routes.itinerary;
const digest = sha(readFileSync(route.component));

const headers = {
  "Cache-Control": "no-store",
  "Content-Security-Policy":
    "default-src 'self'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'",
  "X-Content-Type-Options": "nosniff",
};
const address = "127.0.0.1:49316";
let transitions = [],
  busy = false;
function publish(task, s) {
  const entry = {
    task,
    revision: s.revision,
    status: s.status,
    subscription: s.subscription,
  };
  if (JSON.stringify(transitions.at(-1)) !== JSON.stringify(entry))
    transitions = [...transitions.slice(-63), entry];
}
const canonical = (v) =>
  Array.isArray(v)
    ? v.map(canonical)
    : v !== null && typeof v === "object"
      ? Object.fromEntries(
          Object.keys(v)
            .sort()
            .map((k) => [k, canonical(v[k])]),
        )
      : v;
function verifiedInput(effect, record) {
  const { target, input_digest } = effect;
  delete effect.input_digest;
  const method = effect.id.split(":").at(-1);
  const args =
    method === "book_option"
      ? record.offers.map((o) => ({
          case_id: record.case_id,
          option: o.option,
        }))
      : ["flight_status", "search_alternatives"].includes(method)
        ? [{ flight: record.original_flight }]
        : [];
  const candidates =
    target === "policies"
      ? [
          {
            op: "search",
            query: "replacement fare rail manager approval threshold",
          },
        ]
      : ["research_supplier", "booking_supplier"].includes(target)
        ? args.map((a) => ({
            method: "tools/call",
            params: { name: method, arguments: a },
          }))
        : [];
  for (const value of candidates) {
    const data = Buffer.from(JSON.stringify(canonical(value)));
    const expected = sha(
      JSON.stringify([
        target,
        target === "policies" ? "travel.policies@1" : "local.mcp-client@1",
        Array.from(data),
      ]),
    );
    if (expected === input_digest) effect.input = value;
  }
}
async function pageHistory(task, snapshot, effects) {
  const items = [];
  let after;
  for (let i = 0; i < (effects ? 16 : 64); i++) {
    const page = await site.history({
      op: effects ? "inspect_effects" : "observe",
      execution: task,
      ...(after ? { after } : {}),
    });
    if (page.reset || (effects && page.revision !== snapshot.revision))
      throw new Error("history changed");
    items.push(...page[effects ? "effects" : "events"]);
    if (!page.more) return items;
    after = effects ? items.at(-1).id : page.cursor;
  }
  throw new Error("inspection budget exceeded");
}
async function operate(definition, path, body) {
  let saved = existsSync(bookmark) ? read(bookmark) : null;
  if (path === "/api/revision")
    return saved
      ? {
          task: saved.task,
          revision: (await site.snapshot(saved.task)).revision,
        }
      : { task: null };
  if (path === "/api/open") {
    if (saved && (await site.snapshot(saved.task)).status !== "completed")
      throw new Error("case still open");
    if (
      typeof body.message !== "string" ||
      Buffer.byteLength(body.message) < 1 ||
      Buffer.byteLength(body.message) > 500
    )
      throw new Error("invalid traveller request");
    const id =
      (body.preset === "sold" ? "SOLD" : "TR") + randomBytes(6).toString("hex");
    const { task } = await site.a2a("SendMessage", {
      configuration: { returnImmediately: true },
      message: {
        messageId: id,
        role: "ROLE_USER",
        parts: [{ text: body.message }],
      },
    });
    saved = { case: id, task: task.id };
    write(bookmark, saved);
    transitions = [];
  }
  if (!saved) return { case: null };
  const task = saved.task;
  if (path === "/api/respond") {
    const step = definition.steps.find(
      (s) => s.subscription === body.subscription,
    );
    if (
      !["manager", "traveller", "specialist"].includes(body.role) ||
      !Number.isSafeInteger(body.revision) ||
      body.task !== task ||
      !step?.choices?.includes(body.choice)
    )
      throw new Error("Invalid response");
    await site.call(
      "deliver",
      "execute",
      body.role,
      task,
      String(body.revision),
      body.subscription,
      task + "-web-" + body.revision + "-" + body.role,
      { choice: body.choice },
    );
  }
  let snapshot = await site.snapshot(task);
  publish(task, snapshot);
  for (let i = 0; i < 24 && snapshot.status === "runnable"; i++) {
    snapshot = await site.call("resume", "execute", "api", task);
    publish(task, snapshot);
  }
  if (snapshot.status === "runnable")
    throw new Error("transition budget exceeded");
  const external = await site.a2a("GetTask", { id: task });
  const events = await pageHistory(task, snapshot, false),
    effects = await pageHistory(task, snapshot, true);
  const receipt = await site.call(
    "run",
    "execute",
    "api",
    "view_itinerary",
    "travel.view_itinerary@1",
    { case_id: saved.case },
  );
  const record = JSON.parse(receipt.output_json);
  for (const key of ["offers", "policy", "history"])
    record[key] = JSON.parse(record[key]);
  for (const effect of effects) verifiedInput(effect, record);
  return {
    case: record,
    task,
    protocol: external.status.state,
    execution: {
      status: snapshot.status,
      revision: snapshot.revision,
      subscription: snapshot.subscription,
    },
    effects,
    events,
    definition,
    digest,
  };
}
let http;
try {
  // Export through the public CLI after signature verification using the session trust root.
  const staging = mkdtempSync(join(site.dir, "export-"));
  let definition;
  try {
    mkdirSync(join(staging, ".fastgentic"));
    write(join(staging, ".fastgentic/trust.json"), manifest.trust_roots);
    copyFileSync(route.component, join(staging, "application.wasm"));
    copyFileSync(route.release, join(staging, "application.release.json"));
    await native(
      "fastgentic",
      ["export", "application.wasm", "-o", "definition.json"],
      { cwd: staging },
    );
    definition = read(join(staging, "definition.json")).capabilities.itinerary
      .config;
  } finally {
    rmSync(staging, { recursive: true, force: true });
  }
  await site.services();
  http = createServer(
    { requestTimeout: 10000, headersTimeout: 10000 },
    async (req, res) => {
      const reply = (status, value, type = "application/json") => {
        res.writeHead(status, { ...headers, "Content-Type": type });
        res.end(type === "application/json" ? JSON.stringify(value) : value);
      };
      if (
        req.headers.host !== address ||
        req.headers["sec-fetch-site"] === "cross-site"
      )
        return reply(403, {});
      const path = req.url;
      if (req.method === "GET") {
        const asset = new Map([
          ["/", ["index.html", "text/html"]],
          ["/app.js", ["app.js", "text/javascript"]],
          ["/centre.css", ["centre.css", "text/css"]],
        ]).get(path);
        if (asset)
          return reply(
            200,
            readFileSync(join(travel, "centre", asset[0])),
            asset[1],
          );
        if (path === "/api/activity") return reply(200, { transitions });
        if (!["/api/revision", "/api/case"].includes(path))
          return reply(404, {});
      } else if (req.method === "POST") {
        if (req.headers.origin !== "http://" + address) return reply(403, {});
        if (!["/api/open", "/api/respond"].includes(path))
          return reply(404, {});
      } else return reply(405, {});
      if (busy)
        return reply(409, {
          error: "A case operation is in progress. Refresh after it finishes.",
        });
      busy = true;
      try {
        let body = {};
        if (req.method === "POST") {
          const len = Number(req.headers["content-length"]);
          if (
            !Number.isInteger(len) ||
            len <= 0 ||
            len > 2048 ||
            req.headers["content-type"]?.split(";")[0] !== "application/json"
          )
            return reply(400, {});
          let data = "";
          for await (const chunk of req) data += chunk;
          try {
            body = JSON.parse(data);
          } catch {
            return reply(400, {});
          }
          if (!body || Array.isArray(body) || typeof body !== "object")
            return reply(400, {});
        }
        reply(200, await operate(definition, path, body));
      } catch {
        reply(409, {
          error:
            "The worker could not complete this request. Check your role and refresh the case before retrying.",
        });
      } finally {
        busy = false;
      }
    },
  );
  http.maxConnections = 8;
  http.listen(49316, "127.0.0.1");
  await once(http, "listening");
  console.log("Travel Operations Centre   http://" + address);
  await new Promise((done) => {
    process.once("SIGINT", done);
    process.once("SIGTERM", done);
  });
} finally {
  if (http?.listening) await new Promise((done) => http.close(done));
  await site.close();
}
