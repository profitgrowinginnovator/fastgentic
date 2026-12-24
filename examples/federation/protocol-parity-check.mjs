import assert from "node:assert/strict";
import {
  createHash,
  generateKeyPairSync,
  randomBytes,
  sign,
} from "node:crypto";
import { spawn, execFileSync } from "node:child_process";
import { createServer } from "node:net";
import { once } from "node:events";
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { SendMessageRequest, Message } from "@a2a-js/sdk";
import { JsonRpcTransportFactory } from "@a2a-js/sdk/client";
import { appsClient } from "./apps-host.mjs";
import { compileCatalogue } from "./catalogue-bundle.mjs";
import { gunzipSync } from "node:zlib";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
const [appFile, localFile, sqliteFile] = process.argv.slice(2);
if (!appFile || !localFile || !sqliteFile) {
  throw new Error(
    "Supply the compiled parity fixture, catalogue-enabled local guest and SQLite guest",
  );
}
const app = resolve(appFile);
const sdk = resolve(process.env.FASTGENTIC_CLI ?? "target/debug/fastgentic");
const host = resolve(
  process.env.FASTGENTIC_HOST ?? "target/debug/fastgentic-host",
);
const compiler = resolve(
  process.env.FASTGENTIC_COMPILER ?? "target/debug/fastgentic-compiler",
);
const wasmTools = process.env.WASM_TOOLS ?? "wasm-tools";
const wac = process.env.WAC ?? "wac";
const work = mkdtempSync(join(tmpdir(), "rd10-parity-"));
const sha = (data) => createHash("sha256").update(data).digest("hex");
const write = (name, data) => {
  const out = join(work, name);
  writeFileSync(out, JSON.stringify(data));
  return out;
};
const servers = new Set();
function start(binary, args) {
  const proc = spawn(binary, args, { stdio: ["ignore", "pipe", "inherit"] });
  servers.add(proc);
  proc.once("exit", () => servers.delete(proc));
  return proc;
}
async function port() {
  const server = createServer().listen(0, "127.0.0.1");
  await once(server, "listening");
  const port = server.address().port;
  await new Promise((resolve, reject) =>
    server.close((error) => (error ? reject(error) : resolve())),
  );
  return port;
}
async function retryFetch(input, init) {
  const expires = Date.now() + 220000;
  for (;;) {
    try {
      return await fetch(input, init);
    } catch (error) {
      if (error.cause?.code !== "ECONNREFUSED" || Date.now() >= expires)
        throw error;
      await delay(100);
    }
  }
}
try {
  const token = randomBytes(24).toString("hex");
  const tool = {
    name: "check",
    contract: "invoice.check@1",
    input_field: "invoice",
  };
  const { integrity, styleIntegrity } = await compileCatalogue(work);
  const textObject = (field) => ({
    type: "object",
    properties: { [field]: { type: "string", minLength: 1, maxLength: 512 } },
    required: [field],
    additionalProperties: false,
  });
  const adapter = write("adapter.json", {
    schema_version: "1",
    profile: "local",
    adapters: ["mcp@1", "a2a@1", "ag-ui@1"],
    providers: {},
    bindings: {
      a2a: {
        target: tool.name,
        contract: tool.contract,
        input_field: tool.input_field,
      },
      "ag-ui": {
        target: tool.name,
        contract: tool.contract,
        input_field: tool.input_field,
      },
      mcp: {
        tools: [
          {
            name: tool.name,
            contract: tool.contract,
            description: "Check the input document",
            bound_input: {},
            schema: textObject("invoice"),
            output: textObject("verified"),
            catalogue_view: {
              integrity,
              style_integrity: styleIntegrity,
              profile: "fastgentic.signed-presentation@1",
            },
          },
        ],
      },
    },
  });
  const wat = join(work, "adapter.wat"),
    data = join(work, "adapter-data.wasm"),
    infra = join(work, "adapter.wasm");
  const run = (exe, ...args) => execFileSync(exe, args, { stdio: "inherit" });
  run(compiler, "embed-definition", adapter, wat);
  run(wasmTools, "parse", wat, "-o", data);
  run(
    wac,
    "compose",
    "examples/infrastructure/local.wac",
    "--dep",
    "fastgentic:data=" + data,
    "--dep",
    "fastgentic:local=" + resolve(localFile),
    "--dep",
    "fastgentic:sqlite=" + resolve(sqliteFile),
    "-o",
    infra,
  );
  const key = generateKeyPairSync("ed25519");
  const expiry = Date.now() + 900000,
    tenant = "synthetic",
    key_id = "rd10-local";
  const identity = (actor, scopes) => ({ tenant, actor, scopes });
  const routes = {};
  function route(
    name,
    component,
    contract,
    grants,
    infrastructure = false,
    capability = name,
    signer = { key, tenant, key_id },
  ) {
    const manifest = JSON.stringify({
      schema: 1,
      abi: "fastgentic:runtime/application@0.1.0",
      tenant: signer.tenant,
      capability,
      contract,
      sha256: sha(readFileSync(component)),
      max_grants: grants,
      valid_until_unix_ms: expiry,
    });
    return {
      component,
      infrastructure,
      release: write(name + ".release.json", {
        key_id: signer.key_id,
        manifest,
        signature: sign(
          null,
          Buffer.from(manifest),
          signer.key.privateKey,
        ).toString("hex"),
      }),
    };
  }
  routes.check = route("check", app, tool.contract, []);
  const ids = { owner: identity("owner", ["invoke:check"]) };
  const roots = {
    [key_id]: {
      public_key: key.publicKey
        .export({ type: "spki", format: "der" })
        .subarray(-32)
        .toString("hex"),
      valid_until_unix_ms: expiry,
      revoked: false,
    },
  };
  const deployment = () => ({
    trust_roots: roots,
    identities: ids,
    routes,
    execution_limits: {
      fuel: 600000000,
      deadline_ms: 120000,
      dispatch_depth: 8,
    },
  });
  const restCfg = write("rest.json", deployment());
  write("profile.json", {
    actor: "owner",
    workspace_deployment: "rest.json",
    public: { "invoice.check": [tool.name, tool.contract] },
  });
  const tokenFile = join(work, "token");
  const rest = start(sdk, [
    "sdk",
    "serve",
    work,
    "--port",
    "0",
    "--token-file",
    tokenFile,
  ]);
  const [endpoint] = await Promise.race([
    once(rest.stdout, "data"),
    once(rest, "exit").then(([code]) => {
      throw Error("REST exited " + code);
    }),
  ]);
  const headers = (bearer) => ({
    Authorization: "Bearer " + bearer,
    "Content-Type": "application/json",
  });
  const input = { invoice: "INV-2026-1042" };
  const restResponsePromise = fetch(
    String(endpoint).trim() + "/invoke/invoice.check",
    {
      method: "POST",
      headers: headers(readFileSync(tokenFile, "utf8")),
      body: JSON.stringify(input),
    },
  );
  async function serve(kind, suffix, invoke = true) {
    const addr = "127.0.0.1:" + (await port());
    const grants = [
      "tcp:listen:" + addr,
      "http:token-sha256:" + sha(token),
      ...(invoke ? ["invoke:check", "delegate:check"] : []),
    ];
    routes[kind] = route(
      suffix,
      infra,
      "adapter." + kind + "@1",
      grants,
      true,
      kind,
    );
    ids.api = identity("api", ["invoke:" + kind, ...grants]);
    start(host, [
      "run",
      write(suffix + ".json", deployment()),
      "api",
      kind,
      "adapter." + kind + "@1",
      write(suffix + ".input.json", { listen: addr }),
    ]);
    return "http://" + addr;
  }
  // Independent receiver with its own signing authority and bearer credential.
  // The one-request listener requires a separate process for the negative probe.
  const peer = {
    tenant: "partner",
    key_id: "partner-local",
    key: generateKeyPairSync("ed25519"),
  };
  const peerToken = randomBytes(24).toString("hex");
  async function partner(suffix) {
    const addr = "127.0.0.1:" + (await port());
    const grants = [
      "tcp:listen:" + addr,
      "http:token-sha256:" + sha(peerToken),
      "invoke:check",
      "delegate:check",
    ];
    const config = {
      execution_limits: deployment().execution_limits,
      identities: {
        api: {
          actor: "api",
          tenant: peer.tenant,
          scopes: ["invoke:a2a", ...grants],
        },
      },
      trust_roots: {
        [peer.key_id]: {
          public_key: peer.key.publicKey
            .export({ type: "spki", format: "der" })
            .subarray(-32)
            .toString("hex"),
          valid_until_unix_ms: expiry,
          revoked: false,
        },
      },
      routes: {
        check: route(
          suffix + "-check",
          app,
          tool.contract,
          [],
          false,
          "check",
          peer,
        ),
        a2a: route(suffix, infra, "adapter.a2a@1", grants, true, "a2a", peer),
      },
    };
    start(host, [
      "run",
      write(suffix + ".json", config),
      "api",
      "a2a",
      "adapter.a2a@1",
      write(suffix + ".input.json", { listen: addr }),
    ]);
    return "http://" + addr;
  }
  const partnerUrl = await partner("partner");
  const crossUrl = await partner("cross-token");
  const a2aUrl = await serve("a2a", "a2a");
  const tenantUrl = await serve("a2a", "wrong-tenant");
  const agUiUrl = await serve("ag-ui", "ag-ui");
  const downgradeUrl = await serve("a2a", "downgrade");
  const mcpUrls = new Map();
  for (const ui of [true, false])
    mcpUrls.set(ui, await serve("mcp", "mcp-" + ui));
  const restResponse = await restResponsePromise;
  const restOutput = await restResponse.json();
  assert.equal(restResponse.status, 200, JSON.stringify(restOutput));
  const expected = { verified: "verified-v1" };
  assert.deepEqual(
    restOutput.output_json ? JSON.parse(restOutput.output_json) : restOutput,
    expected,
  );
  console.log("REST completed the signed capability.");

  async function send(a2aUrl, credential) {
    const factory = new JsonRpcTransportFactory({
      fetchImpl: (url, init) =>
        retryFetch(url, {
          ...init,
          headers: {
            ...Object.fromEntries(new Headers(init.headers)),
            Authorization: "Bearer " + credential,
          },
        }),
    });
    const a2a = await factory.create(a2aUrl + "/rpc", {
      supportedInterfaces: [
        {
          url: a2aUrl + "/rpc",
          protocolBinding: "JSONRPC",
          protocolVersion: "1.0",
        },
      ],
    });
    const message = await a2a.sendMessage(
      SendMessageRequest.fromJSON({
        message: {
          role: "ROLE_USER",
          messageId: "parity-1",
          parts: [{ text: input.invoice }],
        },
      }),
      { serviceParameters: { "A2A-Version": "1.0" } },
    );
    assert.deepEqual(
      JSON.parse(Message.toJSON(message.message ?? message).parts[0].text),
      expected,
    );
  }
  await Promise.all([send(a2aUrl, token), send(partnerUrl, peerToken)]);
  const cross = await retryFetch(crossUrl + "/rpc", {
    method: "POST",
    headers: { ...headers(token), "A2A-Version": "1.0" },
    body: "{}",
  });
  assert.equal(cross.status, 403);
  console.log(
    "Two signed A2A receivers returned matching results. The partner rejected the other tenant's token.",
  );
  const denied = await retryFetch(tenantUrl + "/rpc", {
    method: "POST",
    headers: { ...headers(token), "A2A-Version": "1.0" },
    body: JSON.stringify({
      id: "tenant-test",
      jsonrpc: "2.0",
      method: "SendMessage",
      params: {
        tenant: "another-tenant",
        message: {
          role: "ROLE_USER",
          messageId: "tenant-test",
          parts: [{ text: input.invoice }],
        },
      },
    }),
  });
  assert.equal(denied.status, 200);
  assert.equal((await denied.json()).error.code, -32602);
  const downgrade = await retryFetch(downgradeUrl + "/rpc", {
    method: "POST",
    headers: { ...headers(token), "A2A-Version": "0.3" },
    body: "{}",
  });
  assert.equal(downgrade.status, 400);
  console.log(
    "Independent A2A client got the same result. The listener refused an unsupported protocol version.",
  );
  const agUi = await retryFetch(agUiUrl + "/agent", {
    method: "POST",
    headers: headers(token),
    body: JSON.stringify({
      threadId: "parity",
      runId: "run-1",
      messages: [{ id: "message-1", role: "user", content: input.invoice }],
      state: {},
      tools: [],
      context: [],
      forwardedProps: {},
    }),
  });
  assert.equal(agUi.status, 200);
  const events = (await agUi.text())
    .split("\n")
    .filter((line) => line.startsWith("data: "))
    .map((line) => JSON.parse(line.slice(6)));
  assert.deepEqual(
    events.map((event) => event.type),
    [
      "RUN_STARTED",
      "TEXT_MESSAGE_START",
      "TEXT_MESSAGE_CONTENT",
      "TEXT_MESSAGE_END",
      "RUN_FINISHED",
    ],
  );
  assert.deepEqual(JSON.parse(events[2].delta), expected);
  console.log("The AG-UI stream delivered the same signed result.");
  let previousSession;
  for (const [ui, reconnect] of [
    [true, false],
    [false, false],
    [false, true],
  ]) {
    const url = new URL(
      "/mcp",
      reconnect ? await serve("mcp", "mcp-reconnect") : mcpUrls.get(ui),
    );
    const pair = ui
      ? appsClient(url, token)
      : {
          client: new Client({ name: "independent-basic", version: "1" }),
          transport: new StreamableHTTPClientTransport(url, {
            requestInit: { headers: headers(token) },
            fetch: retryFetch,
          }),
        };
    try {
      await pair.client.connect(pair.transport, { timeout: 90000 });
      const {
        tools: [discovered],
      } = await pair.client.listTools();
      assert.equal(discovered.name, "check");
      assert.ok(pair.transport.sessionId);
      if (reconnect) assert.notEqual(pair.transport.sessionId, previousSession);
      previousSession = pair.transport.sessionId;
      await assert.rejects(
        pair.client.callTool({ name: "unlisted", arguments: input }),
        (error) => error.code === -32602,
      );
      assert.equal(Boolean(discovered._meta?.ui), ui);
      const unsupportedTask = await fetch(url, {
        method: "POST",
        headers: {
          ...headers(token),
          Accept: "application/json, text/event-stream",
          "MCP-Session-Id": pair.transport.sessionId,
          "MCP-Protocol-Version": "2025-11-25",
        },
        body: JSON.stringify({
          jsonrpc: "2.0",
          id: "unsupported-task",
          method: "tools/call",
          params: { name: "check", arguments: input, task: { ttl: 60_000 } },
        }),
      });
      assert.equal(unsupportedTask.status, 200);
      assert.equal((await unsupportedTask.json()).error.code, -32601);
      assert.deepEqual(
        (await pair.client.callTool({ name: "check", arguments: input }))
          .structuredContent,
        expected,
      );
      if (ui) {
        const {
          contents: [resource],
        } = await pair.client.readResource({
          uri: discovered._meta.ui.resourceUri,
        });
        assert.equal(resource.mimeType, "text/html;profile=mcp-app");
        const bytes = /data-bundle="([A-Za-z0-9+/=]+)"/.exec(
          resource.text,
        )?.[1];
        assert.ok(bytes);
        const bundle = gunzipSync(Buffer.from(bytes, "base64"), {
          maxOutputLength: 1024 * 1024,
        });
        assert.equal(
          createHash("sha256").update(bundle).digest("base64"),
          integrity,
        );
        const style = /<style>([\s\S]*?)<\/style>/.exec(resource.text)?.[1];
        assert.ok(style);
        assert.equal(
          createHash("sha256").update(style).digest("base64"),
          styleIntegrity,
        );
        assert.ok(
          resource.text.includes("style-src 'sha256-" + styleIntegrity + "'"),
        );
      }
    } finally {
      if (pair.transport.sessionId) await pair.transport.terminateSession();
      await pair.client.close();
    }
  }
  console.log(
    "Independent MCP clients got the same result with UI negotiation and structured fallback.",
  );
  console.log(
    JSON.stringify({
      application: sha(readFileSync(app)),
      host: sha(readFileSync(host)),
      infrastructure: sha(readFileSync(infra)),
      scriptIntegrity: integrity,
      styleIntegrity,
    }),
  );
} finally {
  await Promise.all(
    [...servers].map(async (proc) => {
      const done = once(proc, "exit");
      proc.kill("SIGKILL");
      await done;
    }),
  );
  rmSync(work, { force: true, recursive: true });
}
