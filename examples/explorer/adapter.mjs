// Loopback operator adapter. Only configured signed read-only projections are callable.
import { createServer } from "node:http";
import { randomBytes, createHash, timingSafeEqual } from "node:crypto";
import { readFileSync, writeFileSync, unlinkSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { mkdir, lstat, writeFile as writePrivate } from "node:fs/promises";
import { DatabaseSync, backup } from "node:sqlite";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { release, read, sha } from "../travel/runtime.mjs";
const run = promisify(execFile);
const hash = (v) => createHash("sha256").update(v).digest();
// Give the signed observer a consistent snapshot without acquiring the live
// gateway's exclusive directory grant. The request's finally block removes it.
async function inspectionSnapshot(source, tmp) {
  const profile = read(source.deployment);
  const route = profile.routes[source.route];
  const grant = route.files.find(f => f.scope === "fs:history" && f.guest_path === "/data");
  if (!grant?.read_only || route.files.length !== 1 || Object.keys(profile.routes).length !== 1)
    throw Error("Invalid inspection grants");
  const base = dirname(source.deployment);
  const file = resolve(base, grant.path, "executions.sqlite");
  const stat = await lstat(file);
  if (!stat.isFile() || stat.size > 128 * 1024 * 1024)
    throw Error("Invalid inspection source");
  grant.path = join(tmp, "history");
  await mkdir(grant.path, { mode: 0o700 });
  const db = new DatabaseSync(file, { readOnly: true });
  try {
    const deadline = Date.now() + 15000;
    await backup(db, join(grant.path, "executions.sqlite"), {
      rate: 256,
      progress() {
        if (Date.now() > deadline) throw Error("Snapshot deadline exceeded");
      },
    });
  } finally {
    db.close();
  }
  route.component = resolve(base, route.component);
  route.release = resolve(base, route.release);
  const path = join(tmp, "inspection.json");
  await writePrivate(path, JSON.stringify(profile), { mode: 0o600 });
  return path;
}

export async function serveExplorer({
  sources,
  web,
  tokenFile,
  port = 0,
  controls = [],
  audit,
  protocolFile,
}) {
  if (
    !Array.isArray(sources) ||
    !sources.length ||
    sources.length > 16 ||
    new Set(sources.map((s) => s.id)).size !== sources.length
  )
    throw Error("Invalid inspector sources");
  for (const source of sources) {
    if (!/^[a-z][a-z0-9_-]{0,63}$/.test(source.id))
      throw Error("Invalid inspector source");
    const config = read(source.deployment),
      route = config.routes[source.route];
    if (
      !route ||
      config.execution_store ||
      route.files.some((f) => f.read_only !== true) ||
      !config.identities[source.identity]?.scopes.includes(
        "execution:inspect-tenant",
      )
    )
      throw Error("Inspector requires an explicit signed read-only profile");
  }
  if (
    controls.length > 8 ||
    new Set(controls.map((c) => c.id)).size !== controls.length ||
    controls.some(
      (c) =>
        !/^[a-z][a-z0-9_-]{0,63}$/.test(c.id) ||
        typeof c.restart !== "function",
    ) ||
    (controls.length && typeof audit !== "function")
  )
    throw Error("Invalid owned process controls");
  const token = randomBytes(32).toString("hex"),
    expected = hash("Bearer " + token);
  writeFileSync(tokenFile, token, { flag: "wx", mode: 0o600 });
  let authority,
    active = 0;
  const reading = new Set();
  const json = (res, status, data) => {
    res.writeHead(status, {
      "content-type": "application/json",
      "cache-control": "no-store",
      "x-content-type-options": "nosniff",
    });
    res.end(JSON.stringify(data));
  };
  const server = createServer(async (req, res) => {
    try {
      if (req.headers.host !== authority) return json(res, 403, {});
      if (req.method === "GET" && ["/", "/app.js"].includes(req.url)) {
        res.writeHead(200, {
          "content-type": req.url === "/" ? "text/html" : "text/javascript",
          "cache-control": "no-store",
          "content-security-policy":
            "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; connect-src 'self'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
          "x-content-type-options": "nosniff",
        });
        return res.end(
          readFileSync(join(web, req.url === "/" ? "index.html" : "app.js")),
        );
      }
      if (
        req.method !== "POST" ||
        ![
          "/sources",
          "/graph",
          "/operations",
          "/audit",
          "/audit-export",
          "/effects",
          "/events",
          "/artifact",
          "/definition",
          "/restart",
          "/protocol",
        ].includes(req.url) ||
        (req.headers.origin && req.headers.origin !== "http://" + authority)
      )
        return json(res, 403, {});
      if (!timingSafeEqual(hash(req.headers.authorization ?? ""), expected))
        return json(res, 401, {});
      const length = Number(req.headers["content-length"]);
      if (
        !Number.isSafeInteger(length) ||
        length < 2 ||
        length > 8192 ||
        req.headers["transfer-encoding"] ||
        req.headers["content-type"]?.split(";")[0].trim() !== "application/json"
      )
        return json(res, 400, {});
      if (active >= 2) return json(res, 429, {});
      active++;
      try {
        let size = 0;
        const chunks = [];
        req.setTimeout(10000, () => req.destroy());
        for await (const chunk of req) {
          size += chunk.length;
          if (size > 8192) throw Error("Input budget");
          chunks.push(chunk);
        }
        req.setTimeout(0);
        const data = JSON.parse(Buffer.concat(chunks));
        if (!data || typeof data !== "object" || Array.isArray(data))
          return json(res, 400, {});
        if (req.url === "/sources") {
          if (Object.keys(data).length) return json(res, 400, {});
          return json(res, 200, {
            protocol_available: Boolean(protocolFile),
            controls: controls.map(({ id, label }) => ({ id, label })),
            sources: sources.map(({ id, label, artifact, definition }) => ({
              id,
              label,
              artifact_available: Boolean(artifact && definition),
            })),
          });
        }
        if (req.url === "/protocol") {
          if (Object.keys(data).length || !protocolFile)
            return json(res, 400, {});
          let events = [];
          try {
            const info = await import("node:fs/promises").then((fs) =>
              fs.stat(protocolFile),
            );
            if (info.size > 1052672)
              throw Error("Protocol telemetry exceeds budget");
            const lines = readFileSync(protocolFile, "utf8")
              .trim()
              .split("\n")
              .filter(Boolean);
            events = lines.slice(-256).map((line) => {
              const {
                id,
                protocol,
                version,
                method,
                peer,
                execution,
                status,
                duration_ms,
              } = JSON.parse(line);
              return {
                id,
                protocol,
                version,
                method,
                peer,
                execution,
                status,
                duration_ms,
              };
            });
            return json(res, 200, { events, more: lines.length > 256 });
          } catch (error) {
            if (error.code !== "ENOENT") throw error;
          }
          return json(res, 200, { events, more: false });
        }
        if (req.url === "/restart") {
          const target = controls.find((c) => c.id === data.target);
          if (!target || Object.keys(data).length !== 1)
            return json(res, 400, {});
          await audit({
            schema_version: 1,
            action: "owned-process-restart",
            target: target.id,
            phase: "intent",
            timestamp: new Date().toISOString(),
          });
          try {
            const result = await target.restart();
            await audit({
              schema_version: 1,
              action: "owned-process-restart",
              target: target.id,
              phase: "receipt",
              ...result,
            });
            return json(res, 200, result);
          } catch (error) {
            await audit({
              schema_version: 1,
              action: "owned-process-restart",
              target: target.id,
              phase: "failed",
              timestamp: new Date().toISOString(),
            });
            throw error;
          }
        }
        const source = sources.find((s) => s.id === data.source);
        if (["/artifact", "/definition"].includes(req.url)) {
          if (!source || Object.keys(data).length !== 1)
            return json(res, 400, {});
          if (!source.artifact || !source.definition)
            return json(res, 404, { error: "Verified definition unavailable" });
          const metadata = read(source.artifact),
            bytes = readFileSync(source.definition);
          if (
            bytes.length > 1048576 ||
            sha(bytes) !== metadata.definition_sha256 ||
            metadata.verified !== true
          )
            throw Error("Definition integrity failure");
          if (req.url === "/artifact") return json(res, 200, metadata);
          res.writeHead(200, {
            "content-type": "application/json",
            "cache-control": "no-store",
            "x-content-type-options": "nosniff",
            "content-disposition":
              'attachment; filename="' + source.id + '.definition.json"',
          });
          return res.end(bytes);
        }

        if (
          !source ||
          Object.keys(data).some(
            (k) => !["source", "execution", "after"].includes(k),
          ) ||
          !(
            data.after === null ||
            (typeof data.after === "string" && data.after.length <= 256)
          ) ||
          (["/effects", "/events"].includes(req.url) &&
            !/^[A-Za-z0-9_-]{1,160}$/.test(data.execution ?? "")) ||
          (["/graph", "/operations"].includes(req.url) &&
            data.execution !== undefined) ||
          (req.url === "/operations" && data.after !== null) ||
          (["/audit", "/audit-export"].includes(req.url) &&
            (typeof data.execution !== "string" ||
              !/^[a-f0-9]{64}$/.test(data.execution) ||
              (data.after !== null && !/^[a-f0-9]{64}$/.test(data.after))))
        )
          return json(res, 400, {});
        const query = {
          op:
            req.url === "/operations"
              ? "inspect_operations"
              : req.url === "/audit"
                ? "inspect_audit"
                : req.url === "/audit-export"
                  ? "export_audit"
                  : req.url === "/graph"
                    ? "inspect_graph"
                    : req.url === "/events"
                      ? "inspect_events"
                      : "inspect_effects",
          after: data.after,
          ...(req.url !== "/graph" ? { execution: data.execution } : {}),
        };
        // Keep query files outside the source store and remove them after every call.
        const { mkdtemp, writeFile, rm } = await import("node:fs/promises");
        const { tmpdir } = await import("node:os");
        const tmp = await mkdtemp(join(tmpdir(), "fg-inspection-"));
        if (reading.has(source.id)) {
          await rm(tmp, { recursive: true, force: true });
          return json(res, 429, {
            error:
              "A read is already active for this source; retry after it completes.",
          });
        }
        reading.add(source.id);
        try {
          const input = join(tmp, "query.json");
          await writeFile(input, JSON.stringify(query), { mode: 0o600 });
          const { stdout } = await run(
            join(release(), "fastgentic-host"),
            [
              "run",
              await inspectionSnapshot(source, tmp),
              source.identity,
              source.route,
              "local.execution-history@1",
              input,
            ],
            {
              timeout: 120000,
              maxBuffer: 1 << 20,
              env: { ...process.env, RAYON_NUM_THREADS: "4" },
            },
          );
          const value = JSON.parse(stdout);
          if (req.url === "/effects")
            value.effects = value.effects.map(
              ({ id, target, state, fields }) => ({
                id,
                target,
                state,
                ...(fields && {
                  fields: Object.fromEntries(
                    Object.entries(fields).filter(
                      ([key, scalar]) =>
                        [
                          "/model",
                          "/status",
                          "/tokens/input",
                          "/tokens/output",
                          "/citation/id",
                          "/citation/version",
                          "/citation/embedding",
                        ].includes(key) &&
                        ((typeof scalar === "number" &&
                          Number.isFinite(scalar)) ||
                          (typeof scalar === "string" && scalar.length <= 256)),
                    ),
                  ),
                }),
              }),
            );
          return json(res, 200, value);
        } finally {
          reading.delete(source.id);
          await rm(tmp, { recursive: true, force: true });
        }
      } finally {
        active--;
      }
    } catch {
      if (!res.headersSent)
        json(res, 503, { error: "Inspection unavailable; refresh to retry." });
      else res.destroy();
    }
  });
  server.headersTimeout = 10000;
  server.requestTimeout = 150000;
  server.maxConnections = 8;
  try {
    await new Promise((ok, fail) => {
      server.once("error", fail);
      server.listen(port, "127.0.0.1", ok);
    });
    authority = "127.0.0.1:" + server.address().port;
    return {
      url: "http://" + authority,
      close: async () => {
        server.closeAllConnections();
        await new Promise((ok) => server.close(ok));
        unlinkSync(tokenFile);
      },
    };
  } catch (error) {
    unlinkSync(tokenFile);
    throw error;
  }
}
