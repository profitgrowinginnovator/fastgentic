import historicRuntimePins from "../../scripts/binstall/v0.1.0.json" with { type: "json" };
import { services as localServices } from "../services.mjs";
// The showcase owns its synthetic identities and fixtures. All state transitions run in signed WASM.
import { execFile, execFileSync } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { homedir } from "node:os";
import { join, resolve, dirname, delimiter } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as sleep } from "node:timers/promises";
import { promisify } from "node:util";
import { fileURLToPath } from "node:url";

export const root = fileURLToPath(new URL("../../", import.meta.url));
export const travel = join(root, "examples/travel");
export const assets = resolve(
  process.env.FASTGENTIC_EXAMPLE_ASSETS ?? join(root, "target"),
);
export const read = (path) => JSON.parse(readFileSync(path, "utf8"));
export function write(path, value) {
  const tmp = path + "." + randomBytes(8).toString("hex");
  writeFileSync(tmp, JSON.stringify(value) + "\n", { mode: 0o600, flag: "wx" });
  renameSync(tmp, path);
}
export const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
export function release() {
  const cache = join(homedir(), ".cache/fastgentic");
  let pins = historicRuntimePins.platforms["macos-arm64"];
  if (process.env.FASTGENTIC_QUALIFICATION_MANIFEST) {
    const qualification = read(process.env.FASTGENTIC_QUALIFICATION_MANIFEST);
    const platform = {
      "linux-x64": "linux-x86_64",
      "darwin-arm64": "macos-arm64",
    }[process.platform + "-" + process.arch];
    if (
      !process.env.FASTGENTIC_RELEASE_LIB ||
      qualification.schema_version !== 1 ||
      !["local-source-qualification", "prepared-demo-runtime"].includes(qualification.kind) ||
      !platform || qualification.platform !== platform ||
      !["fastgentic-host", "fastgentic-compiler"].every((n) =>
        /^[a-f0-9]{64}$/.test(qualification.binaries?.[n] ?? ""),
      )
    )
      throw new Error("Invalid explicit runtime pin manifest");
    pins = qualification.binaries;
  }
  const paths = process.env.FASTGENTIC_RELEASE_LIB
    ? [process.env.FASTGENTIC_RELEASE_LIB]
    : existsSync(cache)
      ? readdirSync(cache).map((p) => join(cache, p, "libexec/fastgentic"))
      : [];
  if (!process.env.FASTGENTIC_RELEASE_LIB) {
    for (const folder of (process.env.PATH ?? "").split(delimiter)) {
      if (existsSync(join(folder, "fastgentic")))
        paths.push(resolve(folder, "../libexec/fastgentic"));
    }
  }
  for (const lib of paths)
    if (
      ["fastgentic-host", "fastgentic-compiler"].every(
        (n) =>
          existsSync(join(lib, n)) &&
          sha(readFileSync(join(lib, n))) === pins[n],
      )
    )
      return lib;
  throw new Error(
    "Install the qualified Apple Silicon release and run fastgentic doctor, or set FASTGENTIC_RELEASE_LIB to its libexec/fastgentic directory",
  );
}
const run = promisify(execFile);
let ownedNativeSignal;
export function setNativeCancellation(signal) { ownedNativeSignal = signal; }
export async function native(program, args, options = {}) {
  const result = run(program, args, {
    timeout: 220000,
    maxBuffer: 4 << 20,
    env: {
      ...process.env,
      RAYON_NUM_THREADS: process.env.RAYON_NUM_THREADS ?? "4",
    },
    ...options,
    signal: options.signal && ownedNativeSignal ? AbortSignal.any([options.signal, ownedNativeSignal]) : options.signal ?? ownedNativeSignal,
  });
  // execFile rejects on abort before the child has released its listener.
  const child = result.child;
  const closed = new Promise((resolve) => child.once("close", resolve));
  try {
    const { stdout } = await result;
    return stdout.trim() ? JSON.parse(stdout) : null;
  } finally {
    const force = setTimeout(() => {
      if (child.exitCode === null && child.signalCode === null)
        child.kill("SIGKILL");
    }, 4000);
    try {
      await closed;
    } finally {
      clearTimeout(force);
    }
  }
}
const secret = () => randomBytes(32).toString("hex");
function createSession(work, variant) {
  const layout = read(join(travel, variant, "bindings.json"));
  const isCentre = variant === "centre";
  const built = join(assets, isCentre ? "pr-16" : "pr-15");
  const token = secret();
  const grant = (name) =>
    layout.grants[name].map((g) =>
      g === "$session-token" ? "http:token-sha256:" + sha(token) : g,
    );
  const dir = mkdtempSync(join(work, "init-"));
  // All paths in the runtime configuration point into a private, durable session directory.
  try {
    execFileSync("fastgentic", ["init", join(dir, "project")], {
      timeout: 220000,
    });
    for (const name of ["sql", "state", "index", "research", "booking"])
      mkdirSync(join(dir, name), { mode: 0o700 });
    for (const name of [
      "statements",
      "approval/statements",
      ...(isCentre ? ["centre/statements"] : []),
    ])
      cpSync(join(travel, name), join(dir, "statements"), { recursive: true });
    const db = new DatabaseSync(join(dir, "sql/business.sqlite"));
    try {
      const schema = readFileSync(join(travel, "schema.sql"), "utf8");
      db.exec(isCentre ? schema.replaceAll("FG101", "FG216") : schema);
      db.exec(readFileSync(join(travel, "approval/migration.sql"), "utf8"));
      if (isCentre)
        db.exec(readFileSync(join(travel, "centre/schema.sql"), "utf8"));
    } finally {
      db.close();
    }
    for (const [role, port] of [
      ["research", 49313],
      ["booking", 49314],
    ]) {
      const bearer = secret();
      write(join(dir, role, "connection.json"), {
        address: "127.0.0.1:" + port,
        bearer,
      });
      write(join(dir, role + ".json"), {
        port,
        bearer,
        role,
        simulate_sold_out: isCentre,
      });
    }
    const groups = {};
    let trust_roots;
    for (const [group, source] of Object.entries(layout.groups)) {
      const component = join(
        built,
        source.infrastructure
          ? "travel-infrastructure.wasm"
          : "travel/application.wasm",
      );
      const routes = {};
      for (const [alias, r] of Object.entries(source.routes))
        routes[alias] = {
          ...r,
          max_grants: grant(r.max_grants),
          files: r.files.map((f) => ({ ...f, path: join(dir, f.path) })),
        };
      write(join(dir, "bindings.json"), { identities: {}, routes });
      write(join(dir, "lock.json"), { composed: sha(readFileSync(component)) });
      const out = join(dir, group);
      execFileSync(
        "fastgentic",
        [
          "package-profile",
          "--component",
          component,
          "--lock",
          join(dir, "lock.json"),
          "--bindings",
          join(dir, "bindings.json"),
          "--key-id",
          "development",
          "--signing-key",
          join(dir, "project/.fastgentic/development.pem"),
          "--tenant",
          "synthetic",
          "--expiry-ms",
          "4102444800000",
          "--output",
          out,
        ],
        { timeout: 220000 },
      );
      const cfg = read(join(out, "deployment.json"));
      trust_roots = cfg.trust_roots;
      groups[group] = Object.fromEntries(
        Object.entries(cfg.routes).map(([alias, r]) => [
          alias,
          {
            ...r,
            component: join(out, r.component),
            release: join(out, r.release),
            infrastructure: source.infrastructure,
          },
        ]),
      );
    }
    for (const [name, view] of Object.entries(layout.views)) {
      const identities = {};
      for (const [alias, key] of Object.entries(view.identities))
        identities[alias] = {
          ...layout.identities[key],
          scopes: grant(layout.identities[key].scopes),
        };
      write(join(dir, name + ".json"), {
        ...view,
        identities,
        trust_roots,
        resource_policy: layout.policy,
        routes: Object.fromEntries(
          Object.entries(view.routes).map(([route, g]) => [
            route,
            groups[g][route],
          ]),
        ),
      });
    }
    write(join(work, "session.json"), {
      directory: dir.slice(work.length + 1),
      variant,
      token,
    });
  } catch (e) {
    rmSync(dir, { recursive: true, force: true });
    throw e;
  }
}
export async function openSession(work, variant) {
  work = resolve(work);
  mkdirSync(work, { recursive: true, mode: 0o700 });
  // SQLite releases the exclusive connection lock on process death.
  const owner = new DatabaseSync(join(work, "owner.sqlite"));
  try {
    owner.exec("BEGIN EXCLUSIVE");
  } catch (e) {
    owner.close();
    throw new Error("Another process owns this demo session", { cause: e });
  }
  const children = localServices();
  try {
    if (
      existsSync(join(work, "site.json")) &&
      !existsSync(join(work, "session.json"))
    )
      throw new Error(
        "Choose a new directory for the native demo. Keep the previous qualification session for replay.",
      );
    const host = join(release(), "fastgentic-host");
    if (!existsSync(join(work, "session.json"))) createSession(work, variant);
    const session = read(join(work, "session.json"));
    if (session.variant !== variant)
      throw new Error("Choose the directory for this demo variant");
    const dir = join(work, session.directory);
    function call(...args) {
      return invoke(undefined, ...args);
    }
    async function invoke(signal, op, profile, actor, ...args) {
      const payload =
        typeof args.at(-1) === "object" ? join(dir, secret() + ".json") : null;
      if (payload) {
        write(payload, args.at(-1));
        args[args.length - 1] = payload;
      }
      try {
        return await native(host, [
          op,
          join(dir, profile + ".json"),
          actor,
          ...args,
        ], { signal });
      } finally {
        if (payload) rmSync(payload, { force: true });
      }
    }
    async function a2a(method, params) {
      const controller = new AbortController();
      const { signal } = controller;
      const proc = invoke(
        signal,
        "run",
        method === "SendMessage" ? "execute" : "read",
        "api",
        "a2a",
        "adapter.a2a@1",
        { listen: "127.0.0.1:49315" },
      );
      const exchange = async () => {
        const deadline = performance.now() + 90000;
        while (performance.now() < deadline) {
          signal.throwIfAborted();
          let response;
          try {
            response = await fetch("http://127.0.0.1:49315/rpc", {
              method: "POST",
              redirect: "error",
              headers: {
                "content-type": "application/json",
                "A2A-Version": "1.0",
                authorization: "Bearer " + session.token,
              },
              body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }),
              signal: AbortSignal.any([signal, AbortSignal.timeout(120000)]),
            });
          } catch (e) {
            if (e.cause?.code !== "ECONNREFUSED") throw e;
            await sleep(100, undefined, { signal });
            continue;
          }
          if (!response.ok) throw new Error("A2A HTTP " + response.status);
          const msg = await response.json();
          if (msg.error) throw new Error(msg.error.message);
          return msg.result;
        }
        throw new Error("A2A startup timeout");
      };
      // A successful host can exit immediately after writing its response.
      const failed = new Promise((_, reject) => proc.catch(reject));
      try {
        const result = await Promise.race([exchange(), failed]);
        await proc;
        return result;
      } finally {
        // Stop retries before another session can bind the same port.
        controller.abort();
        await proc.catch(() => {});
      }
    }
    async function services() {
      const model = await children.launch("ollama", ["serve"], {
        stdio: "ignore",
        env: {
          ...process.env,
          OLLAMA_MODELS: join(assets, "pr-07/embedding-models"),
          OLLAMA_HOST: "127.0.0.1:49312",
          OLLAMA_NO_CLOUD: "1",
        },
      });
      await Promise.all(
        ["research", "booking"].map(async (role) => {
          const config = join(dir, role + ".json");
          const peer = await children.launch(
            process.execPath,
            [join(travel, "mcp/peer.mjs"), config],
            { stdio: ["ignore", "pipe", "inherit"] },
          );
          await supplierReady(peer, read(config).port);
        }),
      );
      let ok = false;
      for (let i = 0; i < 100; i++) {
        if (model.exitCode !== null)
          throw new Error(
            "Ollama exited. Free loopback port 49312 before starting.",
          );
        try {
          const r = await fetch("http://127.0.0.1:49312/api/tags", {
            signal: AbortSignal.timeout(1000),
          });
          const tags = await r.json();
          ok = tags.models.some(
            (m) =>
              m.digest ===
              "1b226e2802dbb772b5fc32a58f103ca1804ef7501331012de126ab22f67475ef",
          );
        } catch {}
        if (ok) break;
        await sleep(200);
      }
      if (!ok)
        throw new Error(
          "Prepare the pinned all-minilm embedding model before starting the demo.",
        );
      if (!existsSync(join(dir, "policy.ready"))) {
        await call(
          "run",
          "indexer",
          "indexer",
          "policy-index",
          "local.policy-index@1",
          {
            op: "upsert",
            id: "travel-fares",
            expected: 0,
            access: "travel",
            text: readFileSync(
              join(travel, "approval/travel-fares.txt"),
              "utf8",
            ).trim(),
          },
        );
        write(join(dir, "policy.ready"), true);
      }
    }
    const history = (query) =>
      call(
        "run",
        "history",
        "api",
        "history",
        "local.execution-history@1",
        query,
      );
    return {
      dir,
      call,
      a2a,
      services,
      history,
      async itinerary(case_id) {
        if (typeof case_id !== "string" || !case_id.trim())
          throw new Error("Missing itinerary case");
        const receipt = await call(
          "run",
          "execute",
          "api",
          "view_itinerary",
          "travel.view_itinerary@1",
          { case_id },
        );
        return itineraryRecord(receipt, case_id);
      },
      async snapshot(execution) {
        return (await history({ op: "observe", execution })).snapshot;
      },
      async close() {
        try {
          await children.close();
        } finally {
          owner.close();
        }
      },
    };
  } catch (e) {
    await children.close();
    owner.close();
    throw e;
  }
}

// Decode the signed legacy projection once for all retained clients.
// Never use a mismatched case as supplier reconciliation evidence.
export function itineraryRecord(receipt, expected) {
  if (receipt?.status !== "completed" || typeof receipt.output_json !== "string")
    throw new Error("Incomplete itinerary read");
  try {
    const row = JSON.parse(receipt.output_json);
    if (
      typeof expected !== "string" ||
      !expected.trim() ||
      row?.case_id !== expected
    )
      throw new Error();
    const offers = JSON.parse(row.offers);
    const policy = JSON.parse(row.policy);
    const history = JSON.parse(row.history);
    if (
      !Array.isArray(offers) ||
      !Array.isArray(history) ||
      !history.every((event) => typeof event === "string") ||
      !policy ||
      typeof policy !== "object" ||
      Array.isArray(policy)
    )
      throw new Error();
    return { ...row, offers, policy, history };
  } catch {
    // JSON syntax errors may contain excerpts of the private itinerary.
    throw new Error("Invalid itinerary projection");
  }
}

// The peer prints its loopback URL only after listen succeeds.
export function supplierReady(peer, port, timeout = 60000) {
  const expected = Buffer.from("http://127.0.0.1:" + port + "/mcp\n");
  return new Promise((resolve, reject) => {
    let offset = 0;
    const timer = setTimeout(() => finish("Supplier startup timed out"), timeout);
    function finish(message) {
      clearTimeout(timer);
      peer.off("exit", failed);
      peer.stdout.off("data", receive);
      peer.stdout.off("error", failed);
      if (message) reject(new Error(message));
      else resolve();
    }
    function failed() {
      finish("Supplier failed to start");
    }
    function receive(bytes) {
      if (!expected.subarray(offset, offset + bytes.length).equals(bytes))
        return finish("Unexpected supplier address");
      offset += bytes.length;
      if (offset === expected.length) finish();
    }
    peer.once("exit", failed);
    peer.stdout.once("error", failed);
    peer.stdout.on("data", receive);
    if (peer.exitCode !== null || peer.signalCode !== null) failed();
  });
}
