import { attachAutoplay } from "../../house-buying/autoplay.mjs";
// Exercise independent authenticated browser contexts using the actual signed deployment.
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { join } from "node:path";
import { tmpdir } from "node:os";
import {
  mkdtempSync,
  copyFileSync,
  readFileSync,
  writeFileSync,
  rmSync,
} from "node:fs";
const sdk = createRequire(
  new URL("../../../sdk/package.json", import.meta.url),
);
const { chromium } = sdk("playwright");
export async function withGateway(
  work,
  application,
  check,
  web = join(work, "web"),
) {
  let temporaryWeb;
  if (process.env.FASTGENTIC_AUTOPLAY_CONTROL) {
    temporaryWeb = mkdtempSync(join(tmpdir(), "fg-synthetic-browser-"));
    copyFileSync(join(web, "app.js"), join(temporaryWeb, "app.js"));
    writeFileSync(
      join(temporaryWeb, "index.html"),
      readFileSync(join(web, "index.html"), "utf8").replace(
        "</head>",
        '<meta name="fastgentic-demo-mode" content="synthetic-autoplay"></head>',
      ),
    );
    web = temporaryWeb;
  }
  const server = spawn(
    "fastgentic",
    [
      "sdk",
      "serve",
      join(work, application),
      "--web-assets",
      web,
      "--port",
      "0",
      "--principal-digests",
      join(work, "principal-digests.json"),
      "--token-file",
      join(work, "operator.token"),
    ],
    { stdio: ["ignore", "pipe", "inherit"] },
  );
  const exited = once(server, "exit");
  let browserServer;
  try {
    const url = await Promise.race([
      once(server.stdout, "data", { signal: AbortSignal.timeout(30000) }).then(
        ([v]) => v.toString().trim(),
      ),
      exited.then(() => {
        throw Error("Gateway exited before startup");
      }),
    ]);
    assert.match(url, /^http:\/\/127\.0\.0\.1:\d+$/);
    browserServer = await chromium.launchServer({
      ...(process.env.PLAYWRIGHT_CHANNEL
        ? { channel: process.env.PLAYWRIGHT_CHANNEL }
        : {}),
      headless: process.env.FASTGENTIC_SHOWCASE_HEADFUL !== "1",
    });
    const browser = await chromium.connect(browserServer.wsEndpoint());
    await attachAutoplay(browser);
    await check(url, browser);
  } finally {
    try {
      if (browserServer) {
        const timer = setTimeout(
          () => browserServer.process().kill("SIGKILL"),
          5000,
        );
        try {
          await browserServer.close();
        } finally {
          clearTimeout(timer);
        }
      }
    } finally {
      try {
        if (server.exitCode === null && server.signalCode === null) {
          server.kill("SIGINT");
          const timer = setTimeout(() => server.kill("SIGKILL"), 190000);
          try {
            await exited;
          } finally {
            clearTimeout(timer);
          }
        }
      } finally {
        if (temporaryWeb)
          rmSync(temporaryWeb, { recursive: true, force: true });
      }
    }
  }
}

// The projection is a read. A failed refresh never authorises replaying an action.
export async function refreshCase(page) {
  const refresh = page.getByRole("button", {
    name: "Refresh case",
    exact: true,
  });
  const record = page.getByRole("heading", {
    name: "Sale progress",
    exact: true,
  });
  const unavailable = page.getByText(
    "No current record could be retrieved. Check that intake has been recorded, then refresh.",
    { exact: true },
  );
  for (let attempt = 0; attempt < 2; attempt++) {
    await page.bringToFront();
    await refresh.click();
    await page
      .getByRole("button", {
        name: "Refresh case",
        disabled: false,
        exact: true,
      })
      .waitFor({ timeout: 150000 });
    await record.or(unavailable).first().waitFor({ timeout: 150000 });
    if (await record.isVisible()) return;
  }
  throw Error(
    "Assigned case could not be read after two authenticated refreshes",
  );
}
