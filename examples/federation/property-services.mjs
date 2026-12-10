// Fictional records only. Each service process owns its database and one case grant.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { StreamableHTTPServerTransport } from "@modelcontextprotocol/sdk/server/streamableHttp.js";
import { z } from "zod";
import { serveFixture } from "./fixture-http.mjs";

const file = process.argv[2];
if (!file) throw Error("Supply the private service configuration file");
const config = z
  .strictObject({
    service: z.enum(["search", "identity", "bank", "calendar", "registry"]),
    case_id: z.string().regex(/^[A-Za-z0-9-]{1,64}$/),
    port: z.number().int().min(0).max(65535),
    bearer: z.string().min(32).max(256),
  })
  .parse(JSON.parse(readFileSync(file)));
process.umask(0o077);
const db = new DatabaseSync(join(dirname(file), config.service + ".sqlite"));
db.exec(`PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL;
CREATE TABLE IF NOT EXISTS receipt(id TEXT PRIMARY KEY, case_id TEXT NOT NULL, tool TEXT NOT NULL, request TEXT NOT NULL, result TEXT NOT NULL) STRICT;
CREATE TABLE IF NOT EXISTS slot(day INTEGER PRIMARY KEY, case_id TEXT NOT NULL, reservation TEXT NOT NULL UNIQUE) STRICT;`);
const case_id = z.literal(config.case_id);
const key = z.string().regex(/^[a-zA-Z0-9_-]{1,80}$/);
const digest = z.string().regex(/^[a-f0-9]{64}$/);
const amount = z.number().int().nonnegative();
const day = z.number().int().min(1).max(90);
const receipt = z.string().regex(/^demo-[a-f0-9]{32}$/);
const hash = (v) => createHash("sha256").update(v).digest("hex");
function record(tool, args, make) {
  // Tool schemas define the property order. Include every argument in replay comparison.
  const request = JSON.stringify(args),
    id =
      "demo-" +
      hash(
        JSON.stringify([
          config.service,
          config.case_id,
          tool,
          args.idempotency_key,
        ]),
      ).slice(0, 32);
  db.exec("BEGIN IMMEDIATE");
  try {
    const previous = db
      .prepare(
        "SELECT request,result FROM receipt WHERE id=? AND case_id=? AND tool=?",
      )
      .get(id, config.case_id, tool);
    if (previous && previous.request !== request)
      throw Error("Idempotency key already used with different arguments");
    const result = previous
      ? JSON.parse(previous.result)
      : { case_id: config.case_id, receipt: id, ...make(id) };
    if (!previous)
      db.prepare("INSERT INTO receipt VALUES(?,?,?,?,?)").run(
        id,
        config.case_id,
        tool,
        request,
        JSON.stringify(result),
      );
    db.exec("COMMIT");
    return result;
  } catch (error) {
    db.exec("ROLLBACK");
    throw error;
  }
}
function get(tool, id) {
  const row = db
    .prepare("SELECT result FROM receipt WHERE case_id=? AND tool=? AND id=?")
    .get(config.case_id, tool, id);
  if (!row) throw Error("No receipt in this case and service");
  return JSON.parse(row.result);
}
function register(server) {
  const tool = (name, inputSchema, outputSchema, run) =>
    server.registerTool(
      name,
      {
        inputSchema: { case_id, ...inputSchema },
        outputSchema: { case_id, ...outputSchema },
      },
      async (args) => {
        const data = { case_id: config.case_id, ...run(args) };
        return {
          structuredContent: data,
          content: [{ type: "text", text: JSON.stringify(data) }],
        };
      },
    );
  if (config.service === "search") {
    const result = {
      receipt,
      status: z.literal("complete"),
      report: z.string(),
    };
    tool(
      "order_search",
      { idempotency_key: key, search: z.enum(["title", "planning"]) },
      result,
      (args) =>
        record("order_search", args, () => ({
          status: "complete",
          report:
            args.search === "title"
              ? "Fictional title records a restrictive covenant."
              : "Fictional planning file requires an extension certificate.",
        })),
    );
    tool("search_status", { receipt }, { status: result.status }, (args) => ({
      status: get("order_search", args.receipt).status,
    }));
    tool("get_search_report", { receipt }, result, (args) =>
      get("order_search", args.receipt),
    );
  } else if (config.service === "identity") {
    const result = {
      receipt,
      status: z.literal("human_review_required"),
      evidence_digest: digest,
    };
    tool(
      "request_check",
      { idempotency_key: key, evidence_digest: digest },
      result,
      (args) =>
        record("request_check", args, () => ({
          status: "human_review_required",
          evidence_digest: args.evidence_digest,
        })),
    );
    tool("get_check_result", { receipt }, result, (args) =>
      get("request_check", args.receipt),
    );
  } else if (config.service === "bank") {
    // The fictional lender's fixture contains two distinct approval records.
    const revision = z.union([z.literal(1), z.literal(2)]);
    tool(
      "get_mortgage_status",
      { revision },
      { revision, approved_pence: amount, price_pence: amount },
      (args) => ({
        revision: args.revision,
        approved_pence: 50000000,
        price_pence: args.revision === 1 ? 62500000 : 61500000,
      }),
    );
    tool(
      "get_funds_confirmation",
      { revision },
      { revision, confirmed_pence: amount },
      (args) => ({ revision: args.revision, confirmed_pence: 50000000 }),
    );
    tool(
      "verify_payment_details",
      { reference: z.string().min(1).max(64) },
      { matches: z.boolean() },
      (args) => ({
        matches: args.reference === "fictional-lender-approved-reference",
      }),
    );
  } else if (config.service === "calendar") {
    const result = { receipt, day, status: z.literal("reserved") };
    tool(
      "get_availability",
      { day },
      { day, available: z.boolean() },
      (args) => ({
        day: args.day,
        available: !db.prepare("SELECT 1 FROM slot WHERE day=?").get(args.day),
      }),
    );
    tool(
      "reserve_completion_slot",
      { idempotency_key: key, day },
      result,
      (args) =>
        record("reserve_completion_slot", args, (id) => {
          if (db.prepare("SELECT 1 FROM slot WHERE day=?").get(args.day))
            throw Error("Requested slot is occupied");
          db.prepare("INSERT INTO slot VALUES(?,?,?)").run(
            args.day,
            config.case_id,
            id,
          );
          return { day: args.day, status: "reserved" };
        }),
    );
    tool(
      "cancel_reservation",
      { idempotency_key: key, reservation: receipt },
      { receipt, status: z.literal("cancelled") },
      (args) =>
        record("cancel_reservation", args, () => {
          const changed = db
            .prepare("DELETE FROM slot WHERE case_id=? AND reservation=?")
            .run(config.case_id, args.reservation);
          if (changed.changes !== 1) throw Error("No active reservation");
          return { status: "cancelled" };
        }),
    );
  } else {
    const signature = {
      receipt,
      document: digest,
      status: z.literal("awaiting_signature"),
    };
    tool(
      "request_signature",
      { idempotency_key: key, document: digest },
      signature,
      (args) =>
        record("request_signature", args, () => ({
          document: args.document,
          status: "awaiting_signature",
        })),
    );
    tool("get_signature_status", { receipt }, signature, (args) =>
      get("request_signature", args.receipt),
    );
    const registration = {
      receipt,
      document: digest,
      status: z.literal("received_for_simulated_registration"),
    };
    tool(
      "submit_registration",
      { idempotency_key: key, document: digest },
      registration,
      (args) =>
        record("submit_registration", args, () => ({
          document: args.document,
          status: "received_for_simulated_registration",
        })),
    );
    tool("get_registration_status", { receipt }, registration, (args) =>
      get("submit_registration", args.receipt),
    );
  }
}
serveFixture(config, async (req, res) => {
  const server = new McpServer({
    name: "fictional-" + config.service,
    version: "1.0.0",
  });
  const transport = new StreamableHTTPServerTransport({
    sessionIdGenerator: undefined,
    enableJsonResponse: true,
  });
  try {
    register(server);
    await server.connect(transport);
    res.once("close", () => {
      void server.close();
    });
    await transport.handleRequest(req, res);
  } catch (error) {
    await server.close();
    throw error;
  }
});
