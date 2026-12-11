// Independent browser and signed-provider qualification. No mocked WASM or HTTP responses.
import assert from "node:assert/strict";
import { mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { createRequire } from "node:module";
import { DatabaseSync } from "node:sqlite";
import { prepareInspectionFixture } from "./fixture.mjs";
import { prepareObserver } from "./prepare.mjs";
import { serveExplorer } from "./adapter.mjs";
import { buildExplorer } from "./build.mjs";
import { assets, write, native, release, sha } from "../travel/runtime.mjs";
const sdk = createRequire(new URL("../../sdk/package.json", import.meta.url));
const root = resolve(process.argv[2]);
const reuse = process.argv[3] === "--reuse";
if (!reuse) mkdirSync(root, { mode: 0o700 });
const sources = [],
  expected = new Map(),
  component = join(assets, "pr-20/observer/infrastructure.wasm");
for (const kind of ["invoice", "network"]) {
  const fixture = reuse
    ? (() => {
        const work = join(root, kind),
          db = new DatabaseSync(join(work, "state/executions.sqlite"), {
            readOnly: true,
          });
        try {
          return {
            work,
            execution: db
              .prepare(
                "SELECT id FROM executions WHERE json_extract(record,'$.parent') IS NULL ORDER BY rowid LIMIT 1",
              )
              .get().id,
          };
        } finally {
          db.close();
        }
      })()
    : await prepareInspectionFixture(join(root, kind), kind);
  if (!reuse && kind === "invoice") {
    const rejected = join(fixture.work, "rejected-input.json");
    write(rejected, { approved: false });
    try {
      const result = await native(join(release(), "fastgentic-host"), [
        "run",
        join(fixture.work, "deployment.json"),
        "worker",
        "validate",
        "invoice.validate@1",
        rejected,
      ]);
      assert.equal(result.status, "failed");
    } catch (error) {
      if (error.code !== 1) throw error;
    }
    const database = new DatabaseSync(
      join(fixture.work, "state/executions.sqlite"),
      { readOnly: true },
    );
    try {
      const failure = database
        .prepare(
          "SELECT id,json_extract(record,'$.failure') code FROM executions WHERE json_extract(record,'$.status')='failed' ORDER BY rowid DESC LIMIT 1",
        )
        .get();
      assert.ok(failure?.code);
      fixture.failure = failure;
    } finally {
      database.close();
    }
  }
  const observer = reuse
    ? {
        deployment: join(root, kind + "-observer/deployment.json"),
        identity: "operator",
        route: "history",
        artifact: join(root, kind + "-observer/artifact.json"),
        definition: join(root, kind + "-observer/canonical.json"),
      }
    : await prepareObserver(
        fixture.work,
        join(root, kind + "-observer"),
        component,
      );
  sources.push({ id: kind, label: kind + " executions", ...observer });
  expected.set(kind, fixture);
  const query = join(root, "query.json");
  write(query, { op: "inspect_graph" });
  for (const actor of ["owner", "operator"]) {
    const page = await native(join(release(), "fastgentic-host"), [
      "run",
      observer.deployment,
      actor,
      "history",
      "local.execution-history@1",
      query,
    ]);
    assert.ok(page.nodes.some((n) => n.id === fixture.execution));
    if (fixture.failure)
      assert.equal(
        page.nodes.find((node) => node.id === fixture.failure.id)?.error_code,
        fixture.failure.code,
      );
  }
  const empty = await native(join(release(), "fastgentic-host"), [
    "run",
    observer.deployment,
    "stranger",
    "history",
    "local.execution-history@1",
    query,
  ]);
  assert.equal(empty.nodes.length, 0);
  for (const actor of ["bare", "foreign"])
    await assert.rejects(
      native(join(release(), "fastgentic-host"), [
        "run",
        observer.deployment,
        actor,
        "history",
        "local.execution-history@1",
        query,
      ]),
    );
  write(query, { op: "inspect_effects", execution: fixture.execution });
  await assert.rejects(
    native(join(release(), "fastgentic-host"), [
      "run",
      observer.deployment,
      "stranger",
      "history",
      "local.execution-history@1",
      query,
    ]),
  );
}
const web = join(root, "web");
await buildExplorer(web);
const tokenFile = join(root, "operator.token");
const site = await serveExplorer({ sources, web, tokenFile });
const token = readFileSync(tokenFile, "utf8");
let browser;
let page;
try {
  const request = async (path, data, auth = token, extra = {}) =>
    fetch(site.url + path, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        Authorization: "Bearer " + auth,
        ...extra,
      },
      body: JSON.stringify(data),
      signal: AbortSignal.timeout(120000),
    });
  assert.equal((await request("/sources", {}, "invalid")).status, 401);
  assert.equal(
    (
      await request("/sources", {}, token, {
        Origin: "http://untrusted.invalid",
      })
    ).status,
    403,
  );
  assert.equal(
    (await request("/graph", { source: "invoice", after: null, op: "cancel" }))
      .status,
    400,
  );
  assert.equal(
    (await request("/graph", { source: "../network", after: null })).status,
    400,
  );
  assert.equal(
    (await request("/restart", { target: "arbitrary-pid" })).status,
    400,
  );
  for (const source of sources) {
    if (source.artifact) {
      const meta = await (
        await request("/artifact", { source: source.id })
      ).json();
      assert.equal(meta.verified, true);
      const bytes = Buffer.from(
        await (
          await request("/definition", { source: source.id })
        ).arrayBuffer(),
      );
      assert.equal(sha(bytes), meta.definition_sha256);
      assert.deepEqual(bytes, readFileSync(source.definition));
    }
    const graph = await (
      await request("/graph", { source: source.id, after: null })
    ).json();
    const fixture = expected.get(source.id),
      db = new DatabaseSync(join(fixture.work, "state/executions.sqlite"), {
        readOnly: true,
      });
    try {
      const persisted = db
        .prepare("SELECT record FROM executions ORDER BY id")
        .all()
        .map((r) => JSON.parse(r.record));
      assert.deepEqual(
        graph.nodes.map((n) => n.id),
        persisted.map((n) => n.id),
      );
      for (const node of graph.nodes) {
        const record = persisted.find((n) => n.id === node.id);
        assert.equal(node.revision, record.revision);
        assert.equal(node.parent, record.parent);
        assert.equal(node.application_digest, record.application_digest);
      }
      if (source.id === "network")
        assert.ok(graph.nodes.some((n) => n.parent === fixture.execution));
    } finally {
      db.close();
    }
    assert.doesNotMatch(
      JSON.stringify(graph),
      /input_json|output_json|checkpoint_hex|delegated_scopes/,
    );
    const effects = await (
      await request("/effects", {
        source: source.id,
        execution: fixture.execution,
        after: null,
      })
    ).json();
    assert.ok(
      effects.effects.every(
        (e) => Object.keys(e).sort().join(",") === "id,state,target",
      ),
    );
  }
  browser = await sdk("playwright").chromium.launch({ headless: true });
  page = await browser.newPage();
  page.setDefaultTimeout(150000);
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(site.url);
  await page.getByLabel("Inspector credential").fill(token);
  await page
    .getByRole("button", { name: "Open inspector", exact: true })
    .click();
  await page
    .getByRole("button", {
      name: expected.get("invoice").execution,
      exact: true,
    })
    .waitFor();
  if (sources[0].artifact) {
    const downloaded = page.waitForEvent("download");
    await page
      .getByRole("button", {
        name: "Download canonical definition",
        exact: true,
      })
      .click();
    const file = await downloaded;
    assert.equal(
      sha(readFileSync(await file.path())),
      JSON.parse(readFileSync(sources[0].artifact)).definition_sha256,
    );
  }
  await page.screenshot({
    path: join(root, "invoice-explorer.png"),
    fullPage: true,
  });
  console.log("Invoice browser projection verified; switching source");
  await page
    .getByLabel("Inspection source", { exact: true })
    .selectOption("network");
  await page
    .getByRole("button", {
      name: expected.get("network").execution,
      exact: true,
    })
    .waitFor();
  assert.equal(
    await page
      .getByRole("button", {
        name: expected.get("invoice").execution,
        exact: true,
      })
      .count(),
    0,
  );
  console.log("Network browser graph verified; inspecting effects");
  await page
    .getByRole("button", {
      name: expected.get("network").execution,
      exact: true,
    })
    .click();
  await page
    .getByRole("region", { name: "Effect journal", exact: true })
    .waitFor();
  await page
    .getByLabel("Search executions", { exact: true })
    .fill("no-such-execution");
  await page.getByText("No matching executions.", { exact: true }).waitFor();
  await page.getByLabel("Search executions", { exact: true }).fill("");
  await page.screenshot({
    path: join(root, "network-explorer.png"),
    fullPage: true,
  });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.screenshot({
    path: join(root, "mobile-explorer.png"),
    fullPage: true,
  });
  await page.getByRole("button", { name: "Sign out", exact: true }).click();
  assert.equal(await page.getByRole("table").count(), 0);
  assert.equal(
    await page
      .getByText(expected.get("network").execution, { exact: true })
      .count(),
    0,
  );
  assert.deepEqual(errors, []);
  console.log(
    JSON.stringify({
      result: "passed",
      fixtures: ["invoice", "network"],
      signed_component_sha256: sha(readFileSync(component)),
      host_sha256: sha(readFileSync(join(release(), "fastgentic-host"))),
      checks: [
        "signed-owner-and-tenant-reads",
        "foreign-and-unassigned-denied",
        "bare-inspection-denied",
        "graph-matches-independent-store",
        "parent-child-link",
        "metadata-redaction",
        "signed-definition-download",
        "HTTP-auth-Origin-injection",
        "real-browser-source-switch-purge",
        "search",
        "signout",
        "mobile-desktop",
      ],
      screenshots: [
        "invoice-explorer.png",
        "network-explorer.png",
        "mobile-explorer.png",
      ],
    }),
  );
} catch (error) {
  if (page) {
    await page.screenshot({
      path: join(root, "explorer-error.png"),
      fullPage: true,
    });
    console.error((await page.locator("body").innerText()).slice(-4000));
  }
  throw error;
} finally {
  await browser?.close();
  await site.close();
}
