import { createHash, timingSafeEqual } from "node:crypto";
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { dirname, join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as delay } from "node:timers/promises";
import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { StreamableHTTPServerTransport } from "@modelcontextprotocol/sdk/server/streamableHttp.js";
import { z } from "zod";

const file = process.argv[2];
const config = JSON.parse(readFileSync(file, "utf8"));
if (
  !["research", "booking", "calendar", "recovery"].includes(config.role) ||
  typeof config.bearer !== "string" ||
  config.bearer.length < 32 ||
  !Number.isInteger(config.port) ||
  config.port < 0 ||
  config.port > 65535
) {
  throw new Error(
    "Expected a supplier role, loopback port and private bearer credential",
  );
}
const digest = (value) => createHash("sha256").update(value).digest();
const credential = digest("Bearer " + config.bearer);
const offers = [
  {
    option: "train-1840",
    mode: "train",
    departure: "18:40",
    arrival: "21:05",
    fare_gbp: 145,
    currency: "GBP",
  },
  {
    option: "flight-1930",
    mode: "flight",
    departure: "19:30",
    arrival: "20:50",
    fare_gbp: 385,
    currency: "GBP",
  },
];
const options = z.enum(["train-1840", "flight-1930"]);
const unavailable = z.array(options).parse(config.unavailable_at_booking ?? []);
const cases = z.string().regex(/^[A-Za-z0-9]{1,40}$/);
const flight = z.enum(["FG101", "FG216"]);
// Synthetic supplier only. A recovery credential can inspect one existing
// booking after restart, without holding a booking credential.
const bookingCase =
  config.role === "booking" && Object.hasOwn(config, "case_id")
    ? cases.parse(config.case_id)
    : null;
const quotedFlight = bookingCase ? flight.parse(config.flight) : null;
const quoteSchema = {
  flight,
  mode: z.enum(["train", "flight"]),
  currency: z.literal("GBP"),
  fare_gbp: z.number().int().positive(),
  departure: z.string().length(5),
  arrival: z.string().length(5),
};
const recoveryCase =
  config.role === "recovery" ? cases.parse(config.case_id) : null;
const db =
  config.role === "booking" || recoveryCase
    ? new DatabaseSync(join(dirname(file), "bookings.sqlite"), {
        readOnly: recoveryCase !== null,
      })
    : null;
if (config.role === "booking") {
  db.exec(
    "PRAGMA busy_timeout=5000; CREATE TABLE IF NOT EXISTS bookings(case_id TEXT PRIMARY KEY, option TEXT NOT NULL); CREATE TABLE IF NOT EXISTS booking_terms(case_id TEXT PRIMARY KEY REFERENCES bookings(case_id), terms TEXT NOT NULL)",
  );
}
const result = (data) => ({
  structuredContent: data,
  content: [{ type: "text", text: JSON.stringify(data) }],
});
const receipt = (case_id, option) =>
  result({ case_id, option, reference: "DEMO-" + case_id });

function register(server) {
  if (config.role === "calendar") {
    server.registerTool(
      "maintenance_window",
      { inputSchema: { node: z.literal("edge-a") } },
      async ({ node }) => ({
        ...result({ node, scheduled: false }),
        isError: false,
      }),
    );
    return;
  }
  if (config.role === "research" && Object.hasOwn(config, "case_id")) {
    const id = cases.parse(config.case_id);
    const original = flight.parse(config.flight);
    const inputSchema = { case_id: z.literal(id), flight: z.literal(original) };
    const reply = (data) => ({
      ...result({ case_id: id, flight: original, ...data }),
      isError: false,
    });
    server.registerTool("flight_status", { inputSchema }, async () =>
      reply({ status: "cancelled" }),
    );
    server.registerTool("search_alternatives", { inputSchema }, async () =>
      reply({ offers }),
    );
    return;
  }
  if (config.role === "research") {
    server.registerTool(
      "flight_status",
      { inputSchema: { flight } },
      async ({ flight }) =>
        result({
          flight,
          origin: flight === "FG216" ? "Amsterdam" : "Edinburgh",
          destination: "London",
          status: "cancelled",
        }),
    );
    server.registerTool(
      "search_alternatives",
      { inputSchema: { flight } },
      async () => result({ offers }),
    );
    return;
  }
  if ((config.simulate_sold_out && !bookingCase) || recoveryCase) {
    server.registerTool(
      "lookup_booking",
      { inputSchema: { case_id: cases } },
      async ({ case_id }) => {
        if (recoveryCase && case_id !== recoveryCase)
          throw new Error("booking unavailable");
        const row = db
          .prepare("SELECT option FROM bookings WHERE case_id=?")
          .get(case_id);
        if (!row) throw new Error("no booking for case");
        const found = receipt(case_id, row.option);
        return recoveryCase ? { ...found, isError: false } : found;
      },
    );
  }
  if (recoveryCase) return;
  server.registerTool(
    "book_option",
    {
      inputSchema: {
        case_id: cases,
        option: options,
        ...(bookingCase ? quoteSchema : {}),
      },
    },
    async ({ case_id, option, ...quote }) => {
      if (bookingCase && bookingCase !== case_id)
        throw new Error("booking unavailable");
      db.exec("BEGIN IMMEDIATE");
      let previous;
      try {
        previous = db
          .prepare("SELECT option FROM bookings WHERE case_id=?")
          .get(case_id);
        if (previous && previous.option !== option)
          throw new Error("case already booked with a different option");
        if (bookingCase) {
          const terms = JSON.stringify(
            Object.keys(quoteSchema).map((k) => quote[k]),
          );
          if (previous) {
            const stored = db
              .prepare("SELECT terms FROM booking_terms WHERE case_id=?")
              .get(case_id);
            if (stored?.terms !== terms)
              throw new Error("unconfirmed booking terms");
          } else {
            const current = {
              ...offers.find((o) => o.option === option),
              flight: quotedFlight,
            };
            if (Object.keys(quoteSchema).some((k) => quote[k] !== current[k]))
              throw new Error("offer changed");
          }
        }
        if (!previous) {
          if (
            unavailable.includes(option) ||
            (config.simulate_sold_out &&
              case_id.startsWith("SOLD") &&
              option === "flight-1930")
          ) {
            throw new Error("option no longer available");
          }
          db.prepare("INSERT INTO bookings VALUES (?,?)").run(case_id, option);
          if (bookingCase)
            db.prepare("INSERT INTO booking_terms VALUES (?,?)").run(
              case_id,
              JSON.stringify(Object.keys(quoteSchema).map((k) => quote[k])),
            );
        }
        db.exec("COMMIT");
      } catch (error) {
        db.exec("ROLLBACK");
        throw error;
      }
      if (!previous && config.crash_probe && case_id.startsWith("CRASH"))
        await delay(20000);
      const booked = receipt(case_id, option);
      return bookingCase ? { ...booked, isError: false } : booked;
    },
  );
}

const http = createServer(
  { requestTimeout: 30000, headersTimeout: 10000 },
  async (req, res) => {
    if (
      req.url !== "/mcp" ||
      req.headers.host !== "127.0.0.1:" + http.address().port ||
      req.headers.origin ||
      !timingSafeEqual(credential, digest(req.headers.authorization ?? ""))
    ) {
      res.writeHead(403).end();
      return;
    }
    if (req.method !== "POST") {
      res.writeHead(405, { Allow: "POST" }).end();
      return;
    }
    const server = new McpServer({ name: "synthetic-travel", version: "1" });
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
    } catch {
      if (!res.headersSent) res.writeHead(500);
      res.end();
      await server.close();
    }
  },
);
http.maxConnections = 32;
http.listen(config.port, "127.0.0.1", () =>
  console.log("http://127.0.0.1:" + http.address().port + "/mcp"),
);
