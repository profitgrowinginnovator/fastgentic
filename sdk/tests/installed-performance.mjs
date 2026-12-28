// Browser qualification for a dedicated, disposable demo home. Never print invites or session URLs.
import { chromium } from "playwright";
import { spawn, execFileSync } from "node:child_process";
import {
  readdirSync,
  existsSync,
  readFileSync,
  mkdtempSync,
  rmSync,
  appendFileSync,
} from "node:fs";
import { resolve, join } from "node:path";
import { once } from "node:events";
import { setTimeout as delay } from "node:timers/promises";
import assert from "node:assert/strict";
import { cpus, totalmem, homedir } from "node:os";
import { createHash } from "node:crypto";
const [home, app, pin, output, count = "5"] = process.argv.slice(2);
assert(
  home && resolve(home) !== homedir() && output && /^[a-f0-9]{7,64}$/.test(pin),
);
const house = ["house-buying", "house-buying-assisted"].includes(app);
const scenario = JSON.parse(
  readFileSync(
    new URL("../../scripts/demos/webchat-browser.json", import.meta.url),
  ),
)[app];
assert(house || scenario);
const dir = resolve(home, ".fastgentic/demos", app),
  sessions = join(dir, "sessions");
const version = readdirSync(join(dir, "versions")).filter((v) =>
  v.startsWith(pin),
);
assert.equal(version.length, 1);
const install = JSON.parse(
  readFileSync(join(dir, "versions", version[0], "installation.json")),
);
const cli = process.env.FASTGENTIC_BIN || "fastgentic";
const browser = await chromium.launch(
  process.env.CHROMIUM_PATH
    ? { executablePath: process.env.CHROMIUM_PATH }
    : { channel: "chrome" },
);
const hash = (file) =>
  createHash("sha256").update(readFileSync(file)).digest("hex");
const metadata = {
  app,
  version: install.manifest.version,
  commit: install.commit,
  installation: version[0],
  cli: execFileSync(cli, ["--version"], { encoding: "utf8" }).trim(),
  cli_sha256: hash(execFileSync("which", [cli], { encoding: "utf8" }).trim()),
  browser: browser.version(),
  os: process.platform,
  arch: process.arch,
  cpus: cpus().length,
  memory_bytes: totalmem(),
};
const now = () => performance.now();
const stats = (values) => {
  const sorted = values.toSorted((a, b) => a - b),
    mean = values.reduce((a, b) => a + b) / values.length,
    p = (f) => sorted[Math.ceil(f * values.length) - 1];
  return {
    n: values.length,
    p50: p(0.5),
    p95: p(0.95),
    p99: p(0.99),
    variance: values.reduce((v, x) => v + (x - mean) ** 2, 0) / values.length,
    per_second: 1000 / mean,
  };
};
const results = [];
try {
  for (let i = 0; i < Number(count); i++) {
    const cache = mkdtempSync(resolve(home, "cold-")),
      previous = new Set(existsSync(sessions) ? readdirSync(sessions) : []);
    const context = await browser.newContext();
    const start = now(),
      elapsed = () => Math.round(now() - start);
    const child = spawn(
      cli,
      ["demo", "run", app, "--version", version[0], "--no-open"],
      {
        env: { ...process.env, HOME: resolve(home), XDG_CACHE_HOME: cache },
        stdio: ["ignore", "pipe", "pipe"],
      },
    );
    const exit = once(child, "exit");
    let log = "",
      peak = 0;
    const monitor = setInterval(() => {
      const rows = execFileSync("ps", ["-axo", "pid=,ppid=,rss="], {
        encoding: "utf8",
      })
        .trim()
        .split("\n")
        .map((x) => x.trim().split(/\s+/).map(Number));
      const ids = new Set([child.pid]);
      let size;
      do {
        size = ids.size;
        for (const [pid, parent] of rows) if (ids.has(parent)) ids.add(pid);
      } while (size !== ids.size);
      peak = Math.max(
        peak,
        rows.reduce((n, [pid, , rss]) => n + (ids.has(pid) ? rss : 0), 0),
      );
    }, 1000);
    for (const stream of [child.stdout, child.stderr])
      stream.on("data", (b) => {
        log = (log + b).slice(-8192);
      });
    try {
      while (
        !log.match(/http:\/\/127\.0\.0\.1:\d+/) &&
        elapsed() < 600000 &&
        child.exitCode === null
      )
        await delay(50);
      const url = log.match(/http:\/\/127\.0\.0\.1:\d+/)?.[0];
      if (!url)
        throw Error(
          "No gateway: " +
            log
              .split("\n")
              .filter((x) => x.startsWith("fastgentic:"))
              .join("")
              .replace(/[a-f0-9]{32,}/g, "[redacted]")
              .slice(0, 180),
        );
      const gateway_ms = elapsed();
      const fresh = readdirSync(sessions).filter(
        (d) => !previous.has(d) && /^[a-f0-9]{32}$/.test(d),
      );
      assert.equal(fresh.length, 1);
      const creds = join(sessions, fresh[0], "credentials/website"),
        actor = house ? "buyer" : scenario.participants[0];
      const invite = readFileSync(join(creds, actor), "utf8").trim();
      const page = await context.newPage();
      page.setDefaultTimeout(180000);
      await page.goto(url);
      await page.getByLabel("Invite code", { exact: true }).fill(invite);
      await page.getByRole("button", { name: "Open workspace" }).click();
      await (
        house
          ? page.getByText("Case overview", { exact: true })
          : page.getByRole("button", {
              name: "Actions for " + scenario.tasks[0].row,
              exact: true,
            })
      ).waitFor();
      const screen_ms = elapsed();
      const post = async (path, key) => {
        const res = await fetch(url + path, {
          method: "POST",
          headers: {
            authorization: "Bearer " + key,
            "content-type": "application/json",
          },
          body: "{}",
          signal: AbortSignal.timeout(30000),
        });
        assert.equal(res.status, 200, path + " " + res.status);
        return res.json();
      };
      let token, expiry = 0;
      const read = async () => {
        if (now() >= expiry) {
          const issued = now();
          const grant = await post("/local-access-token", invite);
          token = grant.access_token;
          expiry = issued + Math.max(0, grant.expires_in - 3) * 1000;
        }
        const t = now();
        const value = await post(
          "/invoke/" + (house ? "matter_portfolio" : "review") + ".entry",
          token,
        );
        assert.equal(value.status, "completed");
        return +(now() - t).toFixed(3);
      };
      const first_ms = await read(),
        ready_ms = elapsed(),
        warm_ms = [];
      for (let j = 0; j < 30; j++) warm_ms.push(await read());
      const row = {
        ...metadata,
        gateway_ms,
        screen_ms,
        first_ms,
        ready_ms,
        warm_ms,
        peak_tree_rss_kib: peak,
        cache_kib: Number(
          execFileSync("du", ["-sk", cache], { encoding: "utf8" }).split(
            /\s/,
          )[0],
        ),
      };
      appendFileSync(output, JSON.stringify(row) + "\n");
      results.push(row);
      console.log(app, i + 1, ready_ms, stats(warm_ms).p95);
    } finally {
      clearInterval(monitor);
      await context.close();
      if (child.exitCode === null) child.kill("SIGINT");
      await exit;
      rmSync(cache, { recursive: true, force: true });
    }
  }
  console.log({
    ready_ms: stats(results.map((r) => r.ready_ms)),
    warm_ms: stats(results.flatMap((r) => r.warm_ms)),
  });
} finally {
  await browser.close();
}
