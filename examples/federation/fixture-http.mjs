// One authenticated synthetic MCP service per loopback listener.
import { createHash, timingSafeEqual } from "node:crypto";
import { createServer } from "node:http";
export function serveFixture({ port, bearer }, handle) {
  if (
    !Number.isInteger(port) ||
    port < 0 ||
    port > 65535 ||
    typeof bearer !== "string" ||
    bearer.length < 32
  )
    throw Error("Supply a loopback port and a private fixture credential");
  const digest = (value) => createHash("sha256").update(value).digest();
  const credential = digest("Bearer " + bearer);
  const server = createServer(
    { requestTimeout: 30000, headersTimeout: 10000 },
    async (req, res) => {
      if (
        req.url !== "/mcp" ||
        req.headers.host !== "127.0.0.1:" + server.address().port ||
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
      // The signed client emits fixed-length messages. Keep stream bodies bounded
      // for independent clients as well.
      const length = req.headers["content-length"];
      if (!length || !/^\d+$/.test(length) || Number(length) > 65536) {
        res.writeHead(413).end();
        return;
      }
      try {
        await handle(req, res);
      } catch {
        if (!res.headersSent) res.writeHead(500);
        res.end();
      }
    },
  );
  server.maxConnections = 32;
  server.listen(port, "127.0.0.1", () =>
    console.log("http://127.0.0.1:" + server.address().port + "/mcp"),
  );
  return server;
}
