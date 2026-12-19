import { open } from "node:fs/promises";
// One isolated visitor, real signed components, local models and read-only operator explorer.
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { join, resolve, dirname, delimiter } from "node:path";
import { fileURLToPath } from "node:url";
import { once } from "node:events";
import { services } from "../services.mjs";
import { assets, read, write, release, sha } from "../travel/runtime.mjs";
import { prepareVisitor } from "../house-buying/portal/workbench.mjs";
import { serveVisitor, workspaces } from "../house-buying/portal/visitor.mjs";
import { prepareObserver, inspectionDeployment } from "../explorer/prepare.mjs";
import { buildExplorer } from "../explorer/build.mjs";
import { serveExplorer } from "../explorer/adapter.mjs";
import { startLegalModel } from "../house-buying/buyerlegal/model.mjs";
import { startAdviceModels } from "../house-buying/knowledge/model.mjs";
const repo = fileURLToPath(new URL("../../", import.meta.url));
async function run(script, ...args) {
  const owned = services();
  try {
    const p = await owned.launch(
      process.execPath,
      [join(repo, script), ...args],
      {
        stdio: "inherit",
        timeout: 1200000,
      },
    );
    const [code, signal] = await once(p, "exit");
    if (code !== 0) throw Error(script + " failed (" + (signal ?? code) + ")");
  } finally {
    await owned.close();
  }
}
export async function startShowcase(
  directory,
  {
    resume = false,
    models = true,
    autoplay = false,
    headless = false,
    tour = false,
    exitAfterAutoplay = false,
  } = {},
) {
  // Preserve retained sessions and the automated compatibility journey.
  // Never provision a new manual portal or leave a test portal running.
  if (!resume && !((autoplay || tour) && headless && exitAfterAutoplay))
    throw Error(
      "The legacy portal is retired for new sessions. Use the signed webchat in examples/house-buying/portfolio/README.md. Existing sessions require --resume.",
    );
  process.umask(0o077);
  autoplay ||= tour;
  if (exitAfterAutoplay && !autoplay)
    throw Error("--exit-after-autoplay requires --autoplay or --tour");
  if (Number(process.versions.node.split(".")[0]) < 24)
    throw Error("Node 24 or later is required");
  if (resume && autoplay)
    throw Error(
      "Autoplay requires a new isolated session; recorded replay is read-only",
    );
  const root = resolve(directory),
    marker = join(root, "showcase-session.json"),
    start = performance.now();
  let sources;
  if (!resume) {
    if (existsSync(root))
      throw Error(
        "Choose a new isolated session directory, or resume an owned showcase session",
      );
    for (const variant of [
      "invoice-ai",
      "conveyancing",
      "audited-workforce",
      "travel",
      "parallel",
      "advisory",
      "federation",
      "explorer",
    ])
      await run("examples/build.mjs", variant);
    await run("examples/models.mjs", "both");
    const previousLifetime = process.env.FASTGENTIC_DEMO_SESSION_MS;
    process.env.FASTGENTIC_DEMO_SESSION_MS = "7200000";
    try {
      await prepareVisitor(root, true);
    } finally {
      if (previousLifetime === undefined)
        delete process.env.FASTGENTIC_DEMO_SESSION_MS;
      else process.env.FASTGENTIC_DEMO_SESSION_MS = previousLifetime;
    }
    const observers = join(root, "inspection");
    mkdirSync(observers, { mode: 0o700 });
    sources = [];
    for (const { folder, app, label } of workspaces) {
      const source = join(root, folder, app),
        deployment = inspectionDeployment(source);
      if (!deployment.execution_store) continue;
      sources.push({
        id: folder,
        label,
        ...(await prepareObserver(
          source,
          join(observers, folder),
          join(assets, "pr-20/observer/infrastructure.wasm"),
        )),
      });
    }
    await buildExplorer(join(observers, "web"));
    write(marker, {
      schema_version: 1,
      kind: "isolated-synthetic-showcase",
      sources,
      host_sha256: sha(readFileSync(join(release(), "fastgentic-host"))),
      compiler_sha256: sha(
        readFileSync(join(release(), "fastgentic-compiler")),
      ),
      prepared_ms: performance.now() - start,
    });
  } else {
    if (!existsSync(marker))
      throw Error(
        "This directory has no completed showcase preparation. Retain it for diagnosis and start a new isolated directory.",
      );
    const saved = read(marker);
    if (
      saved.schema_version !== 1 ||
      saved.kind !== "isolated-synthetic-showcase" ||
      !Array.isArray(saved.sources)
    )
      throw Error("Not an owned showcase session");
    if (
      saved.host_sha256 !==
        sha(readFileSync(join(release(), "fastgentic-host"))) ||
      saved.compiler_sha256 !==
        sha(readFileSync(join(release(), "fastgentic-compiler")))
    )
      throw Error("Resume requires the original qualified host and compiler");
    sources = saved.sources;
  }
  if (autoplay) {
    const control = join(root, "autoplay-control.json");
    write(control, {
      schema_version: 1,
      source: "synthetic-participants",
      paused: false,
      pause_before: [],
      deadline: Date.now() + (tour ? 900000 : 3600000),
    });
    const bin = (process.env.PATH ?? "")
      .split(delimiter)
      .find((folder) => existsSync(join(folder, "fastgentic")));
    if (!bin) throw Error("The qualified public CLI is required for autoplay");
    const owned = services();
    try {
      const child = await owned.launch(
        process.execPath,
        [
          join(
            repo,
            tour
              ? "examples/house-buying/portal/workbench-browser-check.mjs"
              : "examples/federation/visitor-check.mjs",
          ),
          root,
          resolve(bin),
          ...(tour ? ["--tour"] : []),
        ],
        {
          stdio: "inherit",
          timeout: tour ? 900000 : 3600000,
          env: {
            ...process.env,
            FASTGENTIC_AUTOPLAY_CONTROL: control,
            FASTGENTIC_SHOWCASE_HEADFUL: "0",
            FASTGENTIC_PROTOCOL_AUDIT: join(root, "protocol-events.jsonl"),
          },
        },
      );
      const [code, signal] = await once(child, "exit");
      write(marker, {
        ...read(marker),
        autoplay: {
          source: "synthetic-participants",
          mode: tour ? "short-introduction" : "complete-flagship",
          exit: code,
          signal,
          completed: code === 0,
        },
      });
      if (code !== 0)
        console.error(
          "Autoplay stopped. Its recorded error requires inspection before continuing manually.",
        );
    } finally {
      await owned.close();
    }
    if (!read(marker).autoplay.completed)
      throw Error(
        "Compatibility check failed. Inspect its retained audit and runtime state.",
      );
    return;
  }
  const procs = services();
  let inspector, journal;
  try {
    if (models) {
      await startLegalModel(procs);
      await startAdviceModels(procs);
    }
    journal = await open(
      join(root, "inspection/operator-audit.jsonl"),
      "a",
      0o600,
    );
    await serveVisitor(root, procs, {
      onReady: async (result) => {
        const carrier = await procs.launch(
          process.execPath,
          [join(repo, "examples/house-buying/transport.mjs"), root],
          { stdio: ["ignore", "inherit", "inherit", "ipc"] },
          "SIGINT",
        );
        const [message] = await once(carrier, "message", {
          signal: AbortSignal.timeout(15000),
        });
        if (message?.ready !== "approved-message-carrier")
          throw Error("Manual message carrier failed readiness");
        console.log("Manual message carrier PID", carrier.pid, "ready");
        carrier.once("exit", (code, signal) => {
          if (code === 0) console.log("Manual message carrier stopped cleanly");
          if (code && !signal)
            console.error(
              "Manual message carrier stopped; inspect transport-audit.jsonl before continuing.",
            );
        });
        inspector = await serveExplorer({
          sources,
          web: join(root, "inspection/web"),
          tokenFile: join(root, "inspection/operator.token"),
          protocolFile: join(root, "protocol-events.jsonl"),
          controls: result.gateways.map((g) => ({
            id: workspaces.find((w) => w.label === g.label).folder,
            label: g.label,
            restart: g.restart,
          })),
          audit: async (event) => {
            await journal.write(JSON.stringify(event) + "\n");
            await journal.sync();
          },
        });
        const ready = Math.round(performance.now() - start);
        console.log("Operator explorer", inspector.url);
        console.log(
          "Operator credential file",
          join(root, "inspection/operator.token"),
        );
        console.log(
          "All isolated workspaces ready in",
          ready,
          "ms. Ctrl-C stops only this session; durable state is retained.",
        );
        write(marker, { ...read(marker), last_ready_ms: ready });
      },
    });
  } finally {
    await inspector?.close();
    await journal?.close();
    await procs.close();
  }
}
if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [directory, ...flags] = process.argv.slice(2);
  if (
    !directory ||
    flags.some(
      (f) =>
        ![
          "--resume",
          "--without-models",
          "--autoplay",
          "--headless",
          "--tour",
          "--exit-after-autoplay",
        ].includes(f),
    )
  )
    throw Error(
      "Usage: node examples/house-buying/start.mjs EXISTING_DIRECTORY --resume [--without-models] or NEW_DIRECTORY (--autoplay|--tour) --headless --exit-after-autoplay",
    );
  await startShowcase(directory, {
    resume: flags.includes("--resume"),
    models: !flags.includes("--without-models"),
    autoplay: flags.includes("--autoplay"),
    headless: flags.includes("--headless"),
    tour: flags.includes("--tour"),
    exitAfterAutoplay: flags.includes("--exit-after-autoplay"),
  });
}
