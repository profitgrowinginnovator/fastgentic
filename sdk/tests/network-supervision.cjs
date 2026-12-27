// Independent loopback client. Arguments are the CLI, four compiled guests and P3 host.
const fs = require("node:fs"),
  cp = require("node:child_process"),
  crypto = require("node:crypto"),
  assert = require("node:assert/strict");
const { once } = require("node:events"),
  { setTimeout: delay } = require("node:timers/promises");
const { resolve } = require("node:path");
const [cli, calendar, adapter, store, host, lookup] = process.argv
  .slice(2)
  .map((x) => resolve(x));
assert(
  lookup,
  "expected CLI, calendar, composed MCP and execution store components, host, lookup flow",
);
const read = (p) => JSON.parse(fs.readFileSync(p)),
  save = (p, v) => fs.writeFileSync(p, JSON.stringify(v), { mode: 0o600 });
async function check(root) {
  const probe = require("node:net").createServer();
  probe.listen(0, "127.0.0.1");
  await once(probe, "listening");
  const port = probe.address().port;
  probe.close();
  await once(probe, "close");
  const tmp = root + "/workspace/receiver";
  fs.mkdirSync(tmp + "/listener", { recursive: true, mode: 0o700 });
  const live = {
    execution_store: {
      identity: "store",
      route: "state",
      contract: "local.execution-store@1",
      policy_ref: "local",
    },
    identities: {
      store: {
        tenant: "synthetic",
        actor: "store",
        scopes: ["execution-store.manage", "fs:state", "invoke:state"],
      },
    },
  };
  const key = crypto.generateKeyPairSync("ed25519").privateKey;
  fs.writeFileSync(
    tmp + "/private.pem",
    key.export({ type: "pkcs8", format: "pem" }),
    { mode: 0o600 },
  );
  const bearer = crypto.randomBytes(32).toString("hex"),
    listen = "127.0.0.1:" + port,
    perms = [
      "protocol:supervise",
      "invoke:maintenance_window",
      "tcp:listen:" + listen,
      "http:token-sha256:" +
        crypto.createHash("sha256").update(bearer).digest("hex"),
    ];
  live.routes = {};
  live.identities = {
    store: live.identities.store,
    transport: {
      tenant: "synthetic",
      actor: "transport",
      scopes: [...perms, "invoke:mcp"],
    },
  };
  live.execution_limits = {
    fuel: 2000000000,
    deadline_ms: 120000,
    dispatch_depth: 8,
  };
  const clientScopes = [
    "fs:mcp-client",
    "mcp:tool:maintenance_window",
    "tcp:connect:" + listen,
  ];
  fs.mkdirSync(tmp + "/peer");
  save(tmp + "/peer/connection.json", { address: listen, bearer });
  fs.mkdirSync(tmp + "/state");
  for (const [name, route, component] of [
    ["app", "maintenance_window", calendar],
    ["infra", "mcp", adapter],
    ["store", "state", store],
    ["client", "maintenance", adapter],
    ["lookup", "lookup", lookup],
  ]) {
    const cfg = { identities: {} },
      x = { files: [] };
    if (name === "lookup")
      Object.assign(x, {
        capability: "lookup",
        contract: "window.lookup@1",
        max_grants: [...clientScopes, "invoke:maintenance"],
      });
    else if (name === "client")
      Object.assign(x, {
        capability: "mcp-client",
        contract: "local.mcp-client@1",
        max_grants: clientScopes,
        files: [
          {
            scope: "fs:mcp-client",
            guest_path: "/peer",
            read_only: true,
            path: tmp + "/peer",
          },
        ],
      });
    else if (name === "store")
      Object.assign(x, {
        capability: "execution-store",
        contract: "local.execution-store@1",
        max_grants: ["execution-store.manage", "fs:state"],
        files: [
          {
            scope: "fs:state",
            guest_path: "/data",
            read_only: false,
            path: tmp + "/state",
          },
        ],
      });
    else
      Object.assign(x, {
        capability: route,
        contract:
          name === "app" ? "calendar.maintenance_window@1" : "adapter.mcp@1",
        max_grants: name === "app" ? [] : perms,
      });
    cfg.routes = { [route]: x };
    save(tmp + "/bindings.json", cfg);
    save(tmp + "/lock.json", {
      composed: crypto
        .createHash("sha256")
        .update(fs.readFileSync(component))
        .digest("hex"),
    });
    cp.execFileSync(cli, [
      "package-profile",
      "--component",
      component,
      "--lock",
      tmp + "/lock.json",
      "--bindings",
      tmp + "/bindings.json",
      "--signing-key",
      tmp + "/private.pem",
      "--key-id",
      "development",
      "--tenant",
      "synthetic",
      "--expiry-ms",
      "4102444800000",
      "--output",
      tmp + "/" + name,
    ]);
    const site = read(tmp + "/" + name + "/deployment.json");
    for (const k of ["component", "release"])
      site.routes[route][k] = tmp + "/" + name + "/" + site.routes[route][k];
    live.routes[route] = site.routes[route];
    live.trust_roots = site.trust_roots;
    if (name === "infra") live.routes[route].infrastructure = true;
  }
  // Keep the outbound bearer and caller authority outside the receiver deployment.
  const caller = structuredClone(live);
  caller.identities = {
    store: live.identities.store,
    reader: {
      tenant: "synthetic",
      actor: "reader",
      scopes: [...clientScopes, "invoke:maintenance", "invoke:lookup"],
    },
  };
  caller.routes = {
    state: caller.routes.state,
    maintenance: caller.routes.maintenance,
    lookup: caller.routes.lookup,
  };
  fs.mkdirSync(tmp + "/client-state");
  caller.routes.state.files[0].path = tmp + "/client-state";
  save(tmp + "/caller.json", caller);
  delete live.routes.maintenance;
  delete live.routes.lookup;
  save(tmp + "/deployment.json", live);
  save(root + "/config.json", {
    kind: "protocol-receiver",
    profile: "receiver",
    identity: "transport",
    route: "mcp",
    contract: "adapter.mcp@1",
  });
  save(root + "/launch.json", {
    schema_version: 1,
    session: root,
    assets: root,
    runtime: root,
    config: root + "/config.json",
    ports: { receiver: port },
    service: "receiver",
    ready_file: root + "/ready",
  });
  const child = cp.spawn(cli, ["demo-service", root + "/launch.json"], {
    stdio: "inherit",
  });
  const ended = once(child, "exit");
  let exit;
  let session;
  async function rpc(method, id, params) {
    const headers = {
      "Content-Type": "application/json",
      Accept: "application/json, text/event-stream",
      Authorization: "Bearer " + bearer,
      Connection: "close",
    };
    if (session)
      Object.assign(headers, {
        "mcp-session-id": session,
        "mcp-protocol-version": "2025-11-25",
      });
    const r = await fetch("http://" + listen + "/mcp", {
      signal: AbortSignal.timeout(10000),
      method: method ? "POST" : "DELETE",
      headers,
      body: method
        ? JSON.stringify({ jsonrpc: "2.0", method, id, params })
        : undefined,
    });
    session ??= r.headers.get("mcp-session-id");
    assert(r.ok);
    if (id) {
      const b = await r.text();
      const reply = JSON.parse(b.startsWith(":") ? b.split("data: ")[1] : b);
      assert.equal(reply.id, id);
      return reply.error ?? reply.result;
    }
  }
  async function connect() {
    const deadline = Date.now() + 90000;
    while (true) {
      assert.equal(child.exitCode, null);
      assert(Date.now() < deadline, "listener did not become ready");
      try {
        if (fs.existsSync(root + "/ready")) {
          await rpc("initialize", 1, {
            protocolVersion: "2025-11-25",
            capabilities: {},
            clientInfo: { name: "test", version: "1" },
          });
          assert(session);
          break;
        }
      } catch (e) {
        if (e.cause?.code !== "ECONNREFUSED") throw e;
      }
      await delay(100);
    }
    await rpc("notifications/initialized");
  }
  try {
    await connect();
    const original = session;
    for (let k = 0; k < 62; k++) await rpc("tools/list", k + 10, {});
    session = undefined;
    await connect();
    assert.notEqual(session, original);
    const stale = await fetch("http://" + listen + "/mcp", {
      method: "DELETE",
      headers: {
        Authorization: "Bearer " + bearer,
        "mcp-session-id": original,
        "mcp-protocol-version": "2025-11-25",
        Connection: "close",
      },
      signal: AbortSignal.timeout(5000),
    });
    assert.equal(stale.status, 404);
    const res = await rpc("tools/call", 2, {
      name: "maintenance_window",
      arguments: { node: "edge-a" },
    });
    assert.equal(res.isError, false);
    assert.deepEqual(res.structuredContent, {
      node: "edge-a",
      scheduled: false,
    });
    const denied = await rpc("tools/call", 3, {
      name: "maintenance_window",
      arguments: { node: "unmanaged" },
    });
    assert.equal(denied.code, -32602);
    assert(!Object.hasOwn(denied, "structuredContent"));
    await rpc();
    save(tmp + "/call.json", { node: "edge-a" });
    const receipt = JSON.parse(
      cp.execFileSync(
        host,
        [
          "run",
          tmp + "/caller.json",
          "reader",
          "lookup",
          "window.lookup@1",
          tmp + "/call.json",
        ],
        { timeout: 120000 },
      ),
    );
    if (receipt.status !== "completed") {
      const { DatabaseSync } = require("node:sqlite");
      const db = new DatabaseSync(tmp + "/state/executions.sqlite", {
        readOnly: true,
      });
      try {
        console.error(
          "Listener windows",
          db
            .prepare(
              "SELECT status, json_extract(record, '$.output_json') as result, count(*) as total FROM executions GROUP BY status, result",
            )
            .all(),
        );
      } finally {
        db.close();
      }
    }
    assert.equal(receipt.status, "completed");
    assert.deepEqual(JSON.parse(receipt.output_json), {
      ...res.structuredContent,
      failed: res.isError,
    });
    console.log(
      "Single-process listener renewal and stale session rejection passed",
    );
  } finally {
    child.kill("SIGINT");
    const timer = setTimeout(() => child.kill("SIGKILL"), 15000);
    try {
      exit = await ended;
    } finally {
      clearTimeout(timer);
    }
  }
  assert.deepEqual(exit, [0, null]);
}

const root = fs.mkdtempSync(
  fs.realpathSync(require("node:os").tmpdir()) + "/listener-",
);
check(root).finally(() => fs.rmSync(root, { recursive: true, force: true }));
