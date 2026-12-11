// Qualify the React starter against an extracted, signed SDK kit.
import assert from "node:assert/strict";
import { once } from "node:events";
import { spawn } from "node:child_process";
import { copyFileSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";
import { chromium } from "playwright";

const [example, directory] = process.argv.slice(2);
if (!["network", "invoice"].includes(example) || !directory)
  throw Error(
    "Supply network|invoice and the SDK kit or prepared invoice workspace",
  );
const here = dirname(fileURLToPath(import.meta.url));
const starter = join(here, "../../examples/embedded-react");
const work = mkdtempSync(join(tmpdir(), "fastgentic-network-record-"));
const kit = resolve(directory);
const token = join(work, "access-token");
const web = example === "network" ? join(work, "web") : join(kit, "web");
let gateway, browser, exited;
try {
  if (example === "network") {
    await build({
      entryPoints: [join(starter, "app.jsx")],
      bundle: true,
      format: "esm",
      outfile: join(web, "app.js"),
      nodePaths: [join(here, "../node_modules")],
      define: { "process.env.NODE_ENV": '"production"' },
    });
    copyFileSync(join(starter, "index.html"), join(web, "index.html"));
  }
  gateway = spawn(
    "fastgentic",
    [
      "sdk",
      "serve",
      kit,
      "--port",
      "0",
      "--web-assets",
      web,
      "--token-file",
      token,
    ],
    { stdio: ["ignore", "pipe", "inherit"] },
  );
  exited = once(gateway, "exit");
  const address = await Promise.race([
    once(gateway.stdout, "data", { signal: AbortSignal.timeout(60000) }).then(
      ([line]) => line.toString().trim(),
    ),
    exited.then(() => {
      throw Error("SDK gateway stopped before startup");
    }),
  ]);
  assert.match(address, /^http:\/\/127\.0\.0\.1:\d+$/);
  browser = await chromium.launch(
    process.env.PLAYWRIGHT_CHANNEL
      ? { channel: process.env.PLAYWRIGHT_CHANNEL }
      : {},
  );
  const page = await browser.newPage();
  page.setDefaultTimeout(150000);
  await page.goto(address);
  await page.getByLabel("Local access token").fill(readFileSync(token, "utf8"));
  if (example === "invoice") {
    for (const [button, state] of [
      ["Check missing approval", "failed"],
      ["Check with approval", "completed"],
    ]) {
      const pending = page.waitForResponse(
        (r) => new URL(r.url()).pathname === "/invoke/invoice.validate",
      );
      await page.getByRole("button", { name: button }).click();
      const receipt = await (await pending).json();
      assert.equal(receipt.status, state);
      const result = page.getByRole("region", { name: "Invoice check result" });
      await result.getByText(receipt.execution, { exact: true }).waitFor();
      assert.ok((await result.innerText()).includes(state));
      if (state === "completed")
        assert.deepEqual(JSON.parse(receipt.output_json), { approved: true });
      console.log("Invoice approval check", state, receipt.execution);
    }
  } else {
    const response = page.waitForResponse(
      (r) => new URL(r.url()).pathname === "/invoke/network.topology",
    );
    await page.getByRole("button", { name: "Read topology record" }).click();
    const receipt = await (await response).json();
    assert.equal(receipt.status, "completed");
    const panel = page.getByRole("region", {
      name: "Network incident assignment",
    });
    await panel.waitFor();
    const row = JSON.parse(receipt.output_json);
    assert.deepEqual(await panel.locator("dd").allTextContents(), [
      row.node,
      row.link,
      row.engineer,
    ]);
    assert.equal(row.engineer, "field-tech");
    console.log(
      "Network incident record rendered from signed topology execution",
      receipt.execution,
    );
  }
} finally {
  try {
    await browser?.close();
  } finally {
    if (gateway && gateway.exitCode === null && gateway.signalCode === null) {
      gateway.kill("SIGINT");
      const timer = setTimeout(() => gateway.kill("SIGKILL"), 10000);
      try {
        await exited;
      } finally {
        clearTimeout(timer);
      }
    }
    rmSync(work, { recursive: true, force: true });
  }
}
