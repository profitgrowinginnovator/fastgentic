// Exercise independent authenticated browser contexts using the actual signed deployment.
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { join } from "node:path";
const sdk = createRequire(
  new URL("../../../sdk/package.json", import.meta.url),
);
const { chromium } = sdk("playwright");
export async function withGateway(work, application, check) {
  const server = spawn(
    "fastgentic",
    [
      "sdk",
      "serve",
      join(work, application),
      "--web-assets",
      join(work, "web"),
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
    browserServer = await chromium.launchServer(
      process.env.PLAYWRIGHT_CHANNEL
        ? { channel: process.env.PLAYWRIGHT_CHANNEL }
        : {},
    );
    const browser = await chromium.connect(browserServer.wsEndpoint());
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
      if (server.exitCode === null && server.signalCode === null) {
        server.kill("SIGINT");
        const timer = setTimeout(() => server.kill("SIGKILL"), 5000);
        try {
          await exited;
        } finally {
          clearTimeout(timer);
        }
      }
    }
  }
}
