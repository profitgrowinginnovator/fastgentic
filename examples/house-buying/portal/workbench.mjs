// One visitor per directory. Every firm keeps its own signed deployment and credential audience.
import { once } from "node:events";
import { mkdirSync, writeFileSync, existsSync } from "node:fs";
import { join, resolve, dirname } from "node:path";
import { createRequire } from "node:module";
import { workspaces, serveVisitor } from "./visitor.mjs";
import { fileURLToPath } from "node:url";
import { pair } from "./proposal-transfer.mjs";
import { pairEnquiry } from "./enquiry-transfer.mjs";
import { services } from "../../services.mjs";
import { startLegalModel } from "../buyerlegal/model.mjs";
import { startAdviceModels } from "../knowledge/model.mjs";
const here = dirname(fileURLToPath(import.meta.url));
const scripts = {
  sale: "prepare.mjs",
  portfolio: "portfolio-prepare.mjs",
  funding: "funding-prepare.mjs",
  legal: "legal-prepare.mjs",
  seller: "seller-prepare.mjs",
  advice: "../knowledge/advice-check.mjs",
};
async function run(args, timeout = 300000) {
  const owned = services();
  try {
    const child = await owned.launch(process.execPath, args, {
      stdio: "inherit",
      timeout,
    });
    const [code, signal] = await once(child, "exit");
    if (code !== 0)
      throw Error("Workspace preparation failed (" + (signal ?? code) + ")");
  } finally {
    await owned.close();
  }
}
export async function bundleVisitor(root) {
  await run([join(here, "build.mjs"), join(root, "web")]);
  const sdk = createRequire(
    new URL("../../../sdk/package.json", import.meta.url),
  );
  await sdk("esbuild").build({
    entryPoints: {
      serve: join(here, "visitor.mjs"),
      "exchange-authority": join(here, "exchange-authority.mjs"),
      "collect-review-support": join(here, "collect-review-support.mjs"),
    },
    outdir: root,
    outExtension: { ".js": ".mjs" },
    bundle: true,
    // In a bundle every imported module shares the entry's import.meta.url.
    // Keep the visitor entry and omit the helpers' standalone CLI calls.
    dropLabels: ["standaloneCommand"],
    platform: "node",
    format: "esm",
    target: "node24",
  });
}
export async function prepareVisitor(root, federated = true) {
  mkdirSync(root, { mode: 0o700 });
  writeFileSync(join(root, ".gitignore"), "*\n", { flag: "wx", mode: 0o600 });
  for (const { folder: name, label } of workspaces) {
    console.log("Preparing", label);
    const target = join(root, name);
    const args =
      name === "advice"
        ? ["--prepare-portal", target, "buyer-firm"]
        : federated && ["seller", "funding", "portfolio"].includes(name)
          ? [
              target,
              "--federated-inbox",
              ...(name === "portfolio"
                ? []
                : [join(root, "sale/coordinator/legal-keys.json")]),
            ]
          : [target, ...(name === "seller" ? ["--await-review"] : [])];
    await run(
      [
        join(here, scripts[name]),
        ...args,
        ...(name === "sale" && federated ? ["--federated"] : []),
      ],
      600000,
    );
  }
  pair(
    join(root, "funding", "buyerfunding"),
    join(root, "sale", "coordinator"),
  );
  pairEnquiry(
    join(root, "legal", "buyerlegal"),
    join(root, "seller", "sellerfirm"),
  );
  if (federated) {
    const { pairReadiness } =
      await import("../../federation/pair-readiness.mjs");
    pairReadiness(
      join(root, "sale/coordinator"),
      join(root, "funding/readiness-receipt.pub"),
      join(root, "seller/readiness-receipt.pub"),
    );
  }
  await bundleVisitor(root);
  console.log("Private visitor workspace ready", root);
}

if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  process.umask(0o077);
  const [action, path, flag] = process.argv.slice(2);
  if (
    !path ||
    !["prepare", "serve"].includes(action) ||
    (flag && flag !== (action === "serve" ? "--models" : "--federated"))
  )
    throw Error(
      "Usage: node workbench.mjs prepare NEW_DIR [--federated] | serve PRIVATE_DIR [--models]",
    );
  const root = resolve(path);
  if (action === "prepare") await prepareVisitor(root, flag === "--federated");
  else {
    if (!existsSync(join(root, "web", "app.js")))
      throw Error("Prepare the visitor directory before serving");
    const procs = services();
    try {
      if (flag) {
        await startLegalModel(procs);
        await startAdviceModels(procs);
      }
      await serveVisitor(root, procs);
    } finally {
      await procs.close();
    }
  }
}
