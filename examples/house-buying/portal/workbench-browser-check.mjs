import { attachAutoplay } from "../../house-buying/autoplay.mjs";
// Launch only the visitor's bundled entry point, under a clean environment and unrelated cwd.
import assert from "node:assert/strict";
import { once } from "node:events";
import { spawn } from "node:child_process";
import { mkdtempSync, existsSync, readFileSync, rmSync } from "node:fs";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { createInterface } from "node:readline";
import { createRequire } from "node:module";
import { workspaces } from "./visitor.mjs";
const sdk = createRequire(
  new URL("../../../sdk/package.json", import.meta.url),
);
const { chromium } = sdk("playwright");
const [privateDir, binDir, mode] = process.argv.slice(2);
if (
  mode &&
  ![
    "--intake",
    "--negotiation",
    "--resume-negotiation",
    "--resume-reviewed",
    "--resume-legal",
    "--case-review",
    "--tour",
  ].includes(mode)
)
  throw Error("Unknown visitor check");
if (!privateDir || !binDir)
  throw Error(
    "Supply the prepared visitor directory and installed public CLI bin directory",
  );
const work = resolve(privateDir),
  clean = mkdtempSync(join(tmpdir(), "willow-clean-"));
const child = spawn(process.execPath, [join(work, "serve.mjs")], {
  cwd: clean,
  env: {
    HOME: clean,
    PATH: resolve(binDir) + ":/usr/bin:/bin",
    TMPDIR: clean,
    ...(process.env.FASTGENTIC_AUTOPLAY_CONTROL
      ? { FASTGENTIC_AUTOPLAY_CONTROL: process.env.FASTGENTIC_AUTOPLAY_CONTROL }
      : {}),
    ...(process.env.FASTGENTIC_DEMO_PORTS
      ? { FASTGENTIC_DEMO_PORTS: process.env.FASTGENTIC_DEMO_PORTS }
      : {}),
    ...(process.env.FASTGENTIC_RELEASE_LIB
      ? {
          FASTGENTIC_RELEASE_LIB: process.env.FASTGENTIC_RELEASE_LIB,
          FASTGENTIC_QUALIFICATION_MANIFEST:
            process.env.FASTGENTIC_QUALIFICATION_MANIFEST,
        }
      : {}),
  },
  stdio: ["ignore", "pipe", "inherit", "ipc"],
});
let restartSequence = 0;
async function restartOwned(id) {
  const request = "restart-" + ++restartSequence;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      child.removeListener("message", receive);
      reject(Error("Owned restart timeout"));
    }, 60000);
    function receive(value) {
      if (value?.request !== request) return;
      clearTimeout(timer);
      child.removeListener("message", receive);
      value.error ? reject(Error(value.error)) : resolve(value.receipt);
    }
    child.on("message", receive);
    child.send({ op: "restart", id, request });
  });
}
const end = once(child, "exit"),
  deadline = setTimeout(
    () => child.kill(),
    ["--case-review", "--resume-legal", "--resume-reviewed"].includes(mode)
      ? 3600000
      : mode === "--negotiation"
        ? 1800000
        : mode
          ? 900000
          : 90000,
  );
let browser;
// A sibling check may fail while the signed gateways are still serving this test.
const stop = () => {
  if (child.exitCode === null && child.signalCode === null)
    child.kill("SIGTERM");
  browser?.close().catch(() => {});
};
process.once("SIGTERM", stop);
try {
  const urls = [];
  const lines = createInterface({ input: child.stdout });
  for await (const line of lines) {
    const m = line.match(/^(.*) (http:\/\/127\.0\.0\.1:\d+)$/);
    if (m) urls.push(m.slice(1));
    if (urls.length === workspaces.length) break;
  }
  assert.equal(urls.length, workspaces.length);
  browser = await chromium.launch({
    ...(process.env.PLAYWRIGHT_CHANNEL
      ? { channel: process.env.PLAYWRIGHT_CHANNEL }
      : {}),
    headless: process.env.FASTGENTIC_SHOWCASE_HEADFUL !== "1",
  });
  await attachAutoplay(browser);
  const page = await browser.newPage();
  await page.goto(urls[0][1]);
  const nav = page.getByRole("navigation", { name: "Case workspaces" });
  assert.equal(await nav.getByRole("link").count(), workspaces.length);
  for (const [label, address] of urls) {
    await nav.getByRole("link", { name: label, exact: true }).click();
    assert.equal(new URL(page.url()).origin, address);
    await page.getByLabel("Role credential").waitFor();
  }
  const token = readFileSync(join(work, "sale/credentials/buyer"), "utf8");
  const post = async (url) =>
    fetch(url + "/local-access-token", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: "Bearer " + token,
      },
      body: "{}",
      signal: AbortSignal.timeout(15000),
    });
  assert.equal((await post(urls[0][1])).status, 200);
  for (const [, url] of urls.slice(1))
    assert.equal((await post(url)).status, 401);
  if (["--case-review", "--tour"].includes(mode) && process.env.FASTGENTIC_AUTOPLAY_CONTROL) {
    const { bootstrapFlagship } = await import("../../house-buying/bootstrap.mjs");
    await bootstrapFlagship(work, urls.find(([label]) => label === "Sale and dates")[1]);
  }
  if (mode) {
    const { checkVisitorIntake } = await import("./visitor-intake-check.mjs");
    await checkVisitorIntake(browser, urls, work, mode, {
      restart: restartOwned,
    });
  }
  console.log(
    "Six public CLI gateways served the same navigation and distinct credential audiences from an unrelated working directory.",
  );
} finally {
  clearTimeout(deadline);
  if (browser) await browser.close();
  if (child.exitCode === null && child.signalCode === null)
    child.kill("SIGTERM");
  const kill = setTimeout(() => child.kill("SIGKILL"), 10000);
  try {
    await end;
    for (const { folder } of workspaces)
      assert.equal(
        existsSync(join(work, folder, "operator.token")),
        false,
        "Gateway token remained after shutdown: " + folder,
      );
  } finally {
    process.removeListener("SIGTERM", stop);
    clearTimeout(kill);
    rmSync(clean, { recursive: true, force: true });
  }
}
