// Browser qualification for an exported signed record definition and live SDK gateway.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { spawn } from "node:child_process";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";
import { chromium } from "playwright";

const [kit, exported, scenario, output] = process.argv.slice(2);
if (!(kit && exported && scenario && output)) {
  throw Error(
    "Provide a signed SDK profile, CLI export, scenario JSON and evidence directory",
  );
}
const sdk = fileURLToPath(new URL("../", import.meta.url));
const read = (path) => JSON.parse(readFileSync(path, "utf8"));
const { application, capability, input, expected, seed, missing } =
  read(scenario);
const spec = read(exported).ui?.[capability];
assert.equal(spec?.component, "RecordDetail@1");
const work = mkdtempSync(join(tmpdir(), "fastgentic-signed-record-"));
let gateway, browser;
try {
  const tokenFile = join(work, "session-token");
  mkdirSync(output, { recursive: true });
  await build({
    stdin: {
      contents: `
        import React from "react";
        import { createRoot } from "react-dom/client";
        import { FastgenticProvider, FastgenticWorkspace } from "@fastgentic/react";
        const { token, application, capability, input, spec } = globalThis.fixture;
        const getAccessToken = async () => globalThis.fixtureDeny ? "revoked-fixture-token" : token;
        createRoot(document.getElementById("root")).render(<main>
          <h1>Case workspace</h1>
          <FastgenticProvider endpoint={location.origin} allowLocalHttp getAccessToken={getAccessToken}>
            <FastgenticWorkspace application={application} capability={capability}
              input={input} recordSpec={spec} label="Read case"
              onExecution={(receipt) => { globalThis.fixtureReceipt = receipt; }} />
          </FastgenticProvider>
        </main>);
      `,
      resolveDir: sdk,
      loader: "tsx",
    },
    bundle: true,
    format: "esm",
    platform: "browser",
    outfile: join(work, "app.js"),
  });
  // The isolated harness supplies layout and theme for screenshot checks.
  writeFileSync(
    join(work, "index.html"),
    `<!doctype html>
    <html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
    <title>Case workspace</title><style>
      :root{color-scheme:light dark}
      body{font:1rem/1.5 system-ui;margin:0;color:#172537;background:#f7f9fc}
      main{max-width:42rem;margin:auto;padding:1.5rem;overflow-wrap:anywhere}
      button{font:inherit;padding:.55rem 1rem;background:#234676;color:white;border:0;border-radius:.35rem}
      button:focus-visible{outline:3px solid #b34e00;outline-offset:3px}
      dt{font-weight:600} dd{margin:0 0 1rem}
      @media(prefers-color-scheme:dark){body{color:#eef4ff;background:#131d2b}
        button{background:#a9cdff;color:#122742}
        button:focus-visible{outline-color:#ffd199}}
    </style><div id="root"></div><script type="module" src="/app.js"></script></html>`,
  );
  gateway = spawn(
    process.env.FASTGENTIC_CLI || "fastgentic",
    [
      "sdk",
      "serve",
      resolve(kit),
      "--port",
      "0",
      "--web-assets",
      work,
      "--token-file",
      tokenFile,
    ],
    { stdio: ["ignore", "pipe", "inherit"] },
  );
  const address = await Promise.race([
    once(gateway.stdout, "data", { signal: AbortSignal.timeout(60000) }).then(
      ([line]) => line.toString().trim(),
    ),
    once(gateway, "exit").then(() => {
      throw Error("SDK gateway exited before startup");
    }),
  ]);
  assert.match(address, /^http:\/\/127\.0\.0\.1:\d+$/);
  const token = readFileSync(tokenFile, "utf8").trim();
  const post = (path, value) =>
    fetch(address + path, {
      method: "POST",
      headers: {
        authorization: `Bearer ${token}`,
        "content-type": "application/json",
      },
      body: JSON.stringify(value),
      signal: AbortSignal.timeout(180000),
    });
  const discovery = await post("/discover", {});
  assert.equal(discovery.status, 200);
  assert.ok(
    (await discovery.json()).capabilities.includes(
      `${application}.${capability}`,
    ),
  );
  const unauthed = await fetch(address + "/discover", { method: "POST" });
  assert.equal(unauthed.status, 401);
  browser = await chromium.launch({
    headless: true,
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE,
  });
  let seedReceipt = null;
  if (seed) {
    const seeded = await post(`/invoke/${seed.alias}`, seed.input);
    assert.equal(seeded.status, 200, await seeded.clone().text());
    seedReceipt = await seeded.json();
    assert.equal(seedReceipt.status, "completed");
  }

  const page = await browser.newPage();
  page.setDefaultTimeout(180000);
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.addInitScript(
    (fixture) => {
      globalThis.fixture = fixture;
    },
    { token, application, capability, input, spec },
  );
  await page.goto(address);
  await page.keyboard.press("Tab");
  const button = page.getByRole("button", { name: "Read case" });
  assert.ok(
    await button.evaluate((element) => element.matches(":focus-visible")),
  );
  const receiptPending = page.waitForResponse(
    (response) =>
      new URL(response.url()).pathname ===
      `/invoke/${application}.${capability}`,
  );
  await page.keyboard.press("Enter");
  assert.equal((await receiptPending).status(), 200);
  await page.waitForFunction(() => globalThis.fixtureReceipt !== undefined);
  const receipt = await page.evaluate(() => globalThis.fixtureReceipt);
  assert.equal(receipt.status, "completed", JSON.stringify(receipt));
  assert.deepEqual(JSON.parse(receipt.output_json), expected);
  const panel = page.getByRole("region", { name: spec.title });
  await panel.getByRole("heading", { name: spec.title }).waitFor();
  assert.deepEqual(
    await panel.locator("dt").allTextContents(),
    spec.fields.map((f) => f.label),
  );
  assert.deepEqual(
    await panel.locator("dd").allTextContents(),
    spec.fields.map((f) => expected[f.field]),
  );
  const screenshots = [];
  for (const colorScheme of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme });
    const contrast = await page.evaluate(() => {
      const luminance = (color) => {
        const channels = color
          .match(/\d+/g)
          .slice(0, 3)
          .map((value) => {
            const intensity = Number(value) / 255;
            return intensity <= 0.04045
              ? intensity / 12.92
              : ((intensity + 0.055) / 1.055) ** 2.4;
          });
        return (
          channels[0] * 0.2126 + channels[1] * 0.7152 + channels[2] * 0.0722
        );
      };
      return [document.body, document.querySelector("button")].map(
        (element) => {
          const style = getComputedStyle(element);
          const colors = [
            luminance(style.color),
            luminance(style.backgroundColor),
          ];
          return (Math.max(...colors) + 0.05) / (Math.min(...colors) + 0.05);
        },
      );
    });
    assert.ok(
      contrast.every((ratio) => ratio >= 4.5),
      `${colorScheme} contrast: ${contrast}`,
    );
    for (const [width, height] of [
      [1440, 900],
      [1024, 768],
      [390, 844],
      [320, 844],
    ]) {
      await page.setViewportSize({ width, height });
      assert.ok(
        await page.evaluate(
          () => document.documentElement.scrollWidth <= innerWidth,
        ),
      );
      const name = `${colorScheme}-${width}.png`;
      await page.screenshot({
        path: join(output, name),
        animations: "disabled",
      });
      screenshots.push(name);
    }
  }
  const accessibility = await panel.ariaSnapshot();
  assert.match(accessibility, /heading/);
  await page.evaluate(() => {
    globalThis.fixtureDeny = true;
  });
  const deniedPending = page.waitForResponse(
    (response) =>
      new URL(response.url()).pathname ===
      `/invoke/${application}.${capability}`,
  );
  await button.click();
  assert.equal((await deniedPending).status(), 401);
  await page.getByRole("alert").waitFor();
  assert.equal(await panel.count(), 0);
  assert.deepEqual(errors, []);
  writeFileSync(
    join(output, "browser-report.json"),
    JSON.stringify(
      {
        chromium: browser.version(),
        browserBundleSha256: createHash("sha256")
          .update(readFileSync(join(work, "app.js")))
          .digest("hex"),
        receipt,
        seedReceipt,
        accessibility,
        screenshots,
        keyboard: true,
        contrast: true,
        mobileReflow: true,
        errorState: true,
        discovery: true,
        unauthorizedDiscoveryRejected: true,
      },
      null,
      2,
    ),
  );
} finally {
  try {
    await browser?.close();
    if (gateway?.exitCode === null && gateway.pid) {
      const exited = once(gateway, "exit");
      gateway.kill("SIGINT");
      await Promise.race([
        exited,
        new Promise((resolve) => setTimeout(resolve, 5000).unref()),
      ]);
      if (gateway.exitCode === null && gateway.signalCode === null)
        gateway.kill("SIGKILL");
    }
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}
