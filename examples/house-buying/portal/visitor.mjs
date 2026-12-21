import { watchTransport } from "../transport.mjs";
import { attachDeliveries, deliveryOwner } from "../../parent-delivery.mjs";
import { createHash } from "node:crypto";
import { once } from "node:events";
import {
  mkdtempSync,
  mkdirSync,
  copyFileSync,
  readFileSync,
  writeFileSync,
  rmSync,
  lstatSync,
  existsSync,
  realpathSync,
} from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { watchHandoffs } from "./enquiry-relay.mjs";
import { services } from "../../services.mjs";

export const workspaces = [
  { folder: "sale", app: "coordinator", label: "Sale and dates" },
  { folder: "funding", app: "buyerfunding", label: "Funding and gifts" },
  { folder: "legal", app: "buyerlegal", label: "Contract review" },
  { folder: "seller", app: "sellerfirm", label: "Seller enquiries" },
  { folder: "portfolio", app: "estatefirm", label: "Estate portfolio" },
  { folder: "advice", app: "buyer-firm", label: "Cited advice" },
];
export async function startWorkbench(entries, web, procs, additionalLinks = []) {
  const temp = mkdtempSync(join(tmpdir(), "willow-workbench-"));
  try {
    copyFileSync(join(web, "app.js"), join(temp, "app.js"));
    let template = readFileSync(join(web, "index.html"), "utf8");
    if (process.env.FASTGENTIC_AUTOPLAY_CONTROL)
      template = template.replace(
        "</head>",
        '<meta name="fastgentic-demo-mode" content="synthetic-autoplay"></head>',
      );
    writeFileSync(join(temp, "index.html"), template);
    const gateways = [];
    let closing = false;
    for (const { label, work, app, port: requestedPort = 0 } of entries) {
      let child,
        currentExit,
        tokenDigest,
        restarting = false,
        intentional = false;
      let failed;
      const gateway = {
        label,
        url: null,
        pid: null,
        generation: 0,
        exited: new Promise((resolve) => {
          failed = resolve;
        }),
      };
      const tokenFile = join(work, "operator.token");
      const ownerFile = join(work, ".showcase-listener.json");
      const hash = (value) => createHash("sha256").update(value).digest("hex");
      if (existsSync(tokenFile)) {
        const owner = JSON.parse(readFileSync(ownerFile, "utf8"));
        if (
          owner.kind !== "owned-showcase-listener" ||
          owner.application !== app ||
          !Number.isSafeInteger(owner.pid) ||
          owner.pid < 1 ||
          !lstatSync(tokenFile).isFile() ||
          hash(readFileSync(tokenFile)) !== owner.token_sha256
        )
          throw Error("Cannot verify stale listener ownership");
        let gone = false;
        try {
          process.kill(owner.pid, 0);
        } catch (error) {
          if (error.code === "ESRCH") gone = true;
          else throw error;
        }
        if (!gone) throw Error("The owned listener process is still present");
        rmSync(tokenFile);
      }
      const directory = join(work, app);
      const bindings = JSON.parse(readFileSync(join(directory, "profile.json"), "utf8")).parent_deliveries;
      async function launch(port) {
        child = await procs.launch(
          "fastgentic",
          [
            "sdk",
            "serve",
            directory,
            ...(bindings ? ["--parent-stdio"] : []),
            "--port",
            String(port),
            "--web-assets",
            temp,
            "--principal-digests",
            join(work, "principal-digests.json"),
            "--token-file",
            tokenFile,
          ],
          { stdio: [bindings ? "pipe" : "ignore", "pipe", "inherit"] },
          "SIGINT",
        );
        currentExit = once(child, "exit");
        currentExit.then((result) => {
          if (!intentional && !closing) failed(result);
        });
        const url = await Promise.race([
          once(child.stdout, "data", {
            signal: AbortSignal.timeout(30000),
          }).then(([line]) => line.toString().trim()),
          currentExit.then(() => {
            throw Error(label + " exited during startup");
          }),
        ]);
        if (
          !/^http:\/\/127\.0\.0\.1:\d+$/.test(url) ||
          !workspaces.some((item) => item.label === label)
        )
          throw Error("Unexpected workspace address or label");
        if (gateway.url && gateway.url !== url)
          throw Error("Restart changed the owned listener address");
        const ready = await fetch(url, { signal: AbortSignal.timeout(10000) });
        if (!ready.ok) throw Error(label + " failed readiness");
        if (!lstatSync(tokenFile).isFile())
          throw Error("Unexpected listener credential file");
        tokenDigest = hash(readFileSync(tokenFile));
        if (existsSync(ownerFile) && !lstatSync(ownerFile).isFile())
          throw Error("Invalid listener ownership record");
        writeFileSync(
          ownerFile,
          JSON.stringify({
            schema_version: 1,
            kind: "owned-showcase-listener",
            application: app,
            pid: child.pid,
            port: Number(new URL(url).port),
            token_sha256: tokenDigest,
          }),
          { mode: 0o600 },
        );
        if (bindings) attachDeliveries(directory, bindings, child);
        gateway.url = url;
        gateway.pid = child.pid;
        gateway.generation++;
      }
      let initialPort = requestedPort;
      if (existsSync(ownerFile)) {
        const previous = JSON.parse(readFileSync(ownerFile, "utf8"));
        if (
          previous.kind !== "owned-showcase-listener" ||
          previous.application !== app
        )
          throw Error("Listener ownership differs from this workspace");
        if (previous.port !== undefined) {
          if (
            !Number.isSafeInteger(previous.port) ||
            previous.port < 1024 ||
            previous.port > 65535
          )
            throw Error("Invalid retained listener port");
          if (requestedPort && requestedPort !== previous.port) throw Error("Prepared session listener port differs from its original pin");
          initialPort = previous.port;
        }
      }
      await launch(initialPort);
      gateway.restart = async () => {
        if (
          restarting ||
          closing ||
          child.exitCode !== null ||
          child.signalCode !== null
        )
          throw Error("Owned listener cannot restart now");
        restarting = true;
        intentional = true;
        const before = gateway.pid;
        try {
          procs.signalOwned(child, "SIGKILL");
          let timer;
          try {
            await Promise.race([
              currentExit,
              new Promise((_, reject) => {
                timer = setTimeout(
                  () => reject(Error("Owned process did not stop")),
                  5000,
                );
              }),
            ]);
          } finally {
            clearTimeout(timer);
          }
          if (existsSync(tokenFile)) {
            if (
              !lstatSync(tokenFile).isFile() ||
              hash(readFileSync(tokenFile)) !== tokenDigest
            )
              throw Error("Refusing to remove a changed credential file");
            rmSync(tokenFile);
          }
          await launch(Number(new URL(gateway.url).port));
          if (gateway.pid === before)
            throw Error("Restart did not replace the process identity");
          return {
            label,
            pid_before: before,
            pid_after: gateway.pid,
            generation: gateway.generation,
            restarted_at: new Date().toISOString(),
          };
        } catch (error) {
          console.error(
            JSON.stringify({
              event: "owned-listener.restart.failed",
              label,
              reason: String(error.message).slice(0, 256),
            }),
          );
          failed([1, "restart-failed"]);
          throw error;
        } finally {
          restarting = false;
          intentional = false;
        }
      };
      gateways.push(gateway);
    }
    if(additionalLinks.length>8 || additionalLinks.some(link=>!/^http:\/\/127\.0\.0\.1:[0-9]+$/.test(link.url) || !/^[A-Za-z0-9 -]{1,80}$/.test(link.label)))throw Error("Invalid additional local workspace link");
    const links = [...gateways,...additionalLinks]
      .map(
        (g) => '<a rel="noreferrer" href="' + g.url + '">' + g.label + "</a>",
      )
      .join(" · ");
    writeFileSync(
      join(temp, "index.html"),
      template.replace(
        '<div id="root"></div>',
        '<div id="root"></div><nav aria-label="Case workspaces">' +
          links +
          "</nav>",
      ),
    );
    return {
      gateways,
      close: async () => {
        closing = true;
        try {
          await procs.close();
        } finally {
          rmSync(temp, { recursive: true, force: true });
        }
      },
    };
  } catch (error) {
    await procs.close();
    rmSync(temp, { recursive: true, force: true });
    throw error;
  }
}

export async function serveVisitor(root, procs = services(), options = {}) {
  const entries = workspaces.map(({ folder, app, label }) => ({
    work: join(root, folder),
    app,
    label,
  }));
  mkdirSync(join(root, "instructions"), { recursive: true, mode: 0o700 });
  const result = await startWorkbench(entries, join(root, "web"), procs);
  try {
    if (options.onReady) await options.onReady(result);
  } catch (error) {
    await result.close();
    throw error;
  }
  const relayController = new AbortController();
  const relay = Promise.all([
    watchHandoffs(root, relayController.signal),
    ...(deliveryOwner(join(root, "portfolio/estatefirm"))
      ? [watchTransport(root, relayController.signal, { kinds: ["proposal", "enquiry"] })]
      : []),
  ]);
  const ipc = async (message) => {
    if (
      !process.send ||
      !message ||
      Object.keys(message).sort().join(",") !== "id,op,request" ||
      message.op !== "restart" ||
      !/^[a-z0-9_-]{1,64}$/.test(message.request ?? "")
    )
      return;
    const entry = workspaces.find((w) => w.folder === message.id);
    const gateway =
      entry && result.gateways.find((g) => g.label === entry.label);
    if (!gateway) {
      process.send({
        request: message.request,
        error: "Unknown owned process",
      });
      return;
    }
    try {
      const receipt = await gateway.restart();
      if (process.connected)
        process.send({ request: message.request, receipt });
    } catch {
      if (process.connected)
        process.send({
          request: message.request,
          error: "Owned process restart failed",
        });
    }
  };
  if (process.send) process.on("message", ipc);
  let stop;
  const stopping = new Promise((resolve) => {
    stop = resolve;
  });
  const interrupt = () => stop([0, null]);
  for (const sig of ["SIGINT", "SIGTERM"]) process.on(sig, interrupt);
  try {
    for (const { label, url } of result.gateways) console.log(label, url);
    const [code, signal] = await Promise.race([
      ...result.gateways.map((g) => g.exited),
      stopping,
    ]);
    if (code !== 0)
      throw Error("A workspace stopped (" + (signal ?? code) + ")");
  } finally {
    if (process.send) process.removeListener("message", ipc);
    relayController.abort();
    try {
      // Close public listeners immediately while an in-flight private delivery settles.
      await Promise.all([result.close(), relay]);
    } finally {
      for (const sig of ["SIGINT", "SIGTERM"]) process.off(sig, interrupt);
    }
  }
}

if (
  process.argv[1] && existsSync(process.argv[1]) &&
  realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  process.umask(0o077);
  await serveVisitor(fileURLToPath(new URL(".", import.meta.url)));
}
