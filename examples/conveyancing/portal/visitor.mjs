import { once } from "node:events";
import {
  mkdtempSync,
  mkdirSync,
  copyFileSync,
  readFileSync,
  writeFileSync,
  rmSync,
} from "node:fs";
import { join, resolve } from "node:path";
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
export async function startWorkbench(entries, web, procs) {
  const temp = mkdtempSync(join(tmpdir(), "willow-workbench-"));
  try {
    copyFileSync(join(web, "app.js"), join(temp, "app.js"));
    const template = readFileSync(join(web, "index.html"), "utf8");
    writeFileSync(join(temp, "index.html"), template);
    const gateways = [];
    for (const { label, work, app } of entries) {
      const child = await procs.launch(
        "fastgentic",
        [
          "sdk",
          "serve",
          join(work, app),
          "--port",
          "0",
          "--web-assets",
          temp,
          "--principal-digests",
          join(work, "principal-digests.json"),
          "--token-file",
          join(work, "operator.token"),
        ],
        { stdio: ["ignore", "pipe", "inherit"] },
        "SIGINT",
      );
      const exited = once(child, "exit");
      const url = await Promise.race([
        once(child.stdout, "data", { signal: AbortSignal.timeout(30000) }).then(
          ([line]) => line.toString().trim(),
        ),
        exited.then(() => {
          throw Error(
            label +
              " exited during startup. Stop any other gateway using this private directory and retry.",
          );
        }),
      ]);
      if (
        !/^http:\/\/127\.0\.0\.1:\d+$/.test(url) ||
        !workspaces.some((item) => item.label === label)
      )
        throw Error("Unexpected workspace address or label");
      gateways.push({ url, label, exited });
    }
    const links = gateways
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

export async function serveVisitor(root, procs = services()) {
  const entries = workspaces.map(({ folder, app, label }) => ({
    work: join(root, folder),
    app,
    label,
  }));
  mkdirSync(join(root, "instructions"), { recursive: true, mode: 0o700 });
  const result = await startWorkbench(entries, join(root, "web"), procs);
  const relayController = new AbortController();
  const relay = watchHandoffs(root, relayController.signal);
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
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  process.umask(0o077);
  await serveVisitor(fileURLToPath(new URL(".", import.meta.url)));
}
