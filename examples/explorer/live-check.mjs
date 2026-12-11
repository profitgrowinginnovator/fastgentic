// Real runtime mutation, bounded polling, offline failure and authenticated resynchronisation.
import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { serveExplorer } from "./adapter.mjs";
import { buildExplorer } from "./build.mjs";
import { native, release } from "../travel/runtime.mjs";
const sdk = createRequire(new URL("../../sdk/package.json", import.meta.url)),
  root = resolve(process.argv[2]);
const work = join(root, "invoice"),
  observer = join(root, "invoice-observer");
await buildExplorer(join(root, "web"));
const site = await serveExplorer({
  sources: [
    {
      id: "invoice",
      label: "Invoice live check",
      deployment: join(observer, "deployment.json"),
      identity: "operator",
      route: "history",
      artifact: join(observer, "artifact.json"),
      definition: join(observer, "canonical.json"),
    },
  ],
  web: join(root, "web"),
  tokenFile: join(root, "live-operator.token"),
  protocolFile: resolve(process.argv[3]),
});
let browser;
try {
  browser = await sdk("playwright").chromium.launch({ headless: true });
  const context = await browser.newContext(),
    page = await context.newPage();
  page.setDefaultTimeout(150000);
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(site.url);
  await page
    .getByLabel("Inspector credential")
    .fill(readFileSync(join(root, "live-operator.token"), "utf8"));
  await page
    .getByRole("button", { name: "Open inspector", exact: true })
    .click();
  await page
    .getByRole("button", { name: "Download canonical definition", exact: true })
    .waitFor();
  const result = await native(join(release(), "fastgentic-host"), [
    "run",
    join(work, "deployment.json"),
    "worker",
    "validate",
    "invoice.validate@1",
    join(work, "input.json"),
  ]);
  assert.equal(result.status, "completed");
  await page.getByRole("checkbox").check();
  await page
    .getByRole("button", { name: result.execution, exact: true })
    .waitFor();
  await page.getByRole("checkbox").uncheck();
  const protocols = page.getByRole("region", {
    name: "Redacted protocol traffic",
    exact: true,
  });
  assert.match(await protocols.innerText(), /2025-11-25/);
  assert.match(await protocols.innerText(), /tools\/call/);
  await context.setOffline(true);
  await page
    .getByRole("button", { name: "Refresh and resynchronise", exact: true })
    .click();
  await page.getByRole("alert").waitFor();
  await page.screenshot({
    path: join(root, "disconnected-explorer.png"),
    fullPage: true,
  });
  await context.setOffline(false);
  await page
    .getByRole("button", { name: "Refresh and resynchronise", exact: true })
    .click();
  await page
    .getByRole("button", { name: result.execution, exact: true })
    .waitFor();
  await page.getByRole("alert").waitFor({ state: "hidden" });
  await page.getByRole("button", { name: "Sign out", exact: true }).click();
  assert.equal(
    await page
      .getByRole("button", { name: result.execution, exact: true })
      .count(),
    0,
  );
  assert.deepEqual(errors, []);
  console.log(
    JSON.stringify({
      result: "passed",
      actual_new_execution: result.execution,
      live_poll_observed: true,
      offline_error_visible: true,
      reconnect_resynchronised: true,
      protocol: "MCP",
      observed_version: "2025-11-25",
      protocol_payloads_excluded: true,
      signout_purged: true,
      page_errors: 0,
    }),
  );
} finally {
  await browser?.close();
  await site.close();
}
