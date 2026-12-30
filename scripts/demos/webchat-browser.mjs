// Run against a fresh, isolated installation. Never log credentials or retry an action.
import { finishBrowserCheck } from "./webchat-exit.mjs";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  existsSync,
  readFileSync,
  readdirSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { checkEntry } from "../../sdk/tests/house-warmup.mjs";
import {
  verifyJournalRevocation,
  verifyPrivateOffer,
} from "../../sdk/tests/journal-revocation.mjs";

const session = process.argv[2];
const scenarios = JSON.parse(
  readFileSync(new URL("./webchat-browser.json", import.meta.url)),
);
const scenario = scenarios[process.env.FASTGENTIC_BROWSER_DEMO];
const entryButton = scenario
  ? "Actions for " + scenario.tasks[0].row
  : "Actions for Northbank Print";
const { ports } = JSON.parse(
  readFileSync(join(session, "website-launch.json"), "utf8"),
);
const url = "http://127.0.0.1:" + ports.website;
function routeClass(address) {
  const route = new URL(address).pathname.split("/")[1];
  return [
    "invoke",
    "resume",
    "local-access-token",
    "executions",
    "presentation",
    "presentation-actions",
  ].includes(route)
    ? route
    : "other";
}
const directory = join(session, "credentials/website");
const participants = readdirSync(directory)
  .filter((x) => x !== "gateway-operator")
  .sort();
const reviewer = scenario?.reviewer;
const people = participants.filter((person) => person !== reviewer?.actor);
if (reviewer) assert.ok(participants.includes(reviewer.actor));
const code = (name) => readFileSync(join(directory, name), "utf8").trim();
assert.equal(new Set(participants.map(code)).size, participants.length);
// Native package qualification creates the same private handoff directory
// as interactive demo run. Public --no-open smoke still checks manual login.
const handoff = join(session, "website.ready.tabs");
const beforeRestart = process.env.FASTGENTIC_BEFORE_RESTART === "1";
const checkpoint = join(session, "browser-checkpoint.json");
if (beforeRestart) assert.ok(scenario?.records && existsSync(handoff));
async function executionPins(expectedStatus, participant) {
  const { DatabaseSync } = await import("node:sqlite");
  const db = new DatabaseSync(
    join(session, "workspace/project/historystate/executions.sqlite"),
    { readOnly: true },
  );
  try {
    const rows = db
      .prepare(
        `SELECT id, status, json_extract(record, '$.actor') AS actor,
      json_extract(record, '$.application_digest') AS digest
      FROM executions WHERE json_extract(record, '$.route') = ? ORDER BY actor`,
      )
      .all(scenario.records.route)
      .filter((row) => !participant || row.actor === participant);
    assert.deepEqual(
      rows.map((r) => r.actor),
      participant ? [participant] : people,
    );
    if (reviewer && !participant) {
      const workspace = JSON.parse(
        readFileSync(
          new URL(
            "../../examples/" +
              process.env.FASTGENTIC_BROWSER_DEMO +
              "/workspace.json",
            import.meta.url,
          ),
        ),
      );
      if (workspace.assignedInbox.discovery) {
        assert.ok(workspace.assignedInbox.items.every(item => !Object.hasOwn(item, "execution")));
        assert.deepEqual(workspace.assignedInbox.items.map(item => item.id), rows.map(row => row.actor));
      } else assert.deepEqual(
        workspace.assignedInbox.items.map((item) => [item.id, item.execution]),
        rows.map((row) => [row.actor, row.id]),
      );
    }
    return rows.map(({ id, status, actor, digest }) => {
      assert.equal(status, expectedStatus);
      assert.ok(id && digest);
      return [actor, id, digest];
    });
  } finally {
    db.close();
  }
}
// A workspace refresh can replace a table after its menu was opened.
// Only reopen a visibly collapsed menu. Never replay a business action.
async function revealActions(page, task) {
  const menu = { name: "Actions for " + task.row, exact: true };
  const collapsed = page.getByRole("button", { ...menu, expanded: false });
  const unavailable = page
    .getByRole("group", { name: task.row + " actions", exact: true })
    .getByRole("status")
    .filter({ hasText: /^(Actions unavailable\.|No active actions\.)/ });
  const action = page.getByRole("button", {
    name: task.actions[0],
    exact: true,
  });
  await page.getByRole("button", menu).waitFor();
  for (let attempt = 0; attempt < 3; attempt++) {
    if (await action.isVisible()) return;
    if (await collapsed.isVisible()) await collapsed.click();
    await action.or(collapsed).or(unavailable).first().waitFor();
    if (await unavailable.isVisible()) {
      const missing = await unavailable
        .filter({ hasText: /^No active/ })
        .isVisible();
      throw Error(
        missing ? "Task has no active actions" : "Task action lookup failed",
      );
    }
  }
  await action.waitFor();
}

// Launch once per qualification phase. Each sign-in still gets an isolated
// context and the handoff context is discarded before the manual checks.
let handoffBrowser;
if (existsSync(handoff)) {
  const file = join(handoff, "links.json");
  const tickets = JSON.parse(readFileSync(file, "utf8"));
  unlinkSync(file);
  assert.deepEqual(Object.keys(tickets).sort(), participants);
  assert.equal(new Set(Object.values(tickets)).size, participants.length);
  const { chromium } = createRequire(
    new URL("../../sdk/package.json", import.meta.url),
  )("playwright");
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
  });
  try {
    const context = await browser.newContext();
    const tabs = new Map();
    context.setDefaultTimeout(180000);
    await Promise.all(
      participants.map(async (person) => {
        const page = await context.newPage();
        tabs.set(person, page);
        // Report only route classes, never launch URLs, bodies or credentials.
        page.on("requestfailed", (request) => {
          const route = routeClass(request.url());
          if (route !== "other")
            console.log("Participant request failed", person, route);
        });
        page.on("response", (response) => {
          if (!response.ok())
            console.log(
              "Automatic sign-in HTTP status",
              person,
              response.status(),
              routeClass(response.url()),
            );
        });
        const ticket = tickets[person];
        assert.ok(/^[a-f0-9]{64}$/.test(ticket) && ticket !== code(person));
        await page.goto(url + "/#fastgentic-launch=" + ticket).catch(() => {
          throw Error("Private tab failed to open");
        });
        if (person === reviewer?.actor)
          await page
            .getByText("No pending requests.", { exact: true })
            .waitFor();
        else if (ports.receiver)
          await page.getByText("Case overview", { exact: true }).waitFor();
        else
          await page
            .getByRole("button", {
              name: entryButton,
              exact: true,
            })
            .waitFor();
        assert.ok(!new URL(page.url()).hash);
        if (beforeRestart && person !== reviewer?.actor) {
          await revealActions(page, scenario.tasks[0]);
        }
      }),
    );
    console.log("Automatic participant tabs verified", participants.length);
    if (ports.receiver && process.env.FASTGENTIC_TEST_HANDOFF === "1") {
      const { verifyTabs } = await import("../../sdk/tests/tab-handoff.mjs");
      await verifyTabs(context, tabs, tickets, url);
    }
    await context.close();
    if (scenario && !beforeRestart && !ports.receiver) handoffBrowser = browser;
  } finally {
    if (!handoffBrowser) await browser.close();
  }
}
if (beforeRestart) {
  writeFileSync(checkpoint, JSON.stringify(await executionPins("Waiting")), {
    flag: "wx",
    mode: 0o600,
  });
  console.log("Opened concurrent decisions before restart", people.length);
} else if (ports.receiver) {
  assert.deepEqual(people, [
    "buyer",
    "buyer_conveyancer",
    "estate_agent",
    "seller",
    "seller_conveyancer",
  ]);
  const report = await checkEntry(
    url,
    code("buyer"),
    process.env.FASTGENTIC_MEASURE_ENTRY === "1",
  );
  if (report)
    console.log(
      "Authenticated entry samples",
      JSON.stringify({
        mode: ports.models ? "assisted" : "manual",
        stage: process.env.FASTGENTIC_ACTIVATION_STAGE ?? "fresh",
        ...report,
      }),
    );
  execFileSync(
    process.execPath,
    [
      fileURLToPath(
        new URL("../../sdk/tests/house-firm-review.mjs", import.meta.url),
      ),
      session,
      url,
      join(session, "browser-evidence"),
      ports.models ? "--assisted" : "--manual",
      "--prepared",
    ],
    { stdio: "inherit", timeout: 600000 },
  );
  if (
    process.env.FASTGENTIC_COMPLETE_SALE === "1" &&
    process.env.FASTGENTIC_ACTIVATION_STAGE !== "pause"
  ) {
    const receiver = join(session, "workspace/receiver");
    const evidence = join(session, "browser-evidence");
    const check = (script, ...args) =>
      execFileSync(
        process.execPath,
        [
          fileURLToPath(new URL("../../sdk/tests/" + script, import.meta.url)),
          session,
          ...args,
        ],
        {
          stdio: "inherit",
          timeout: 360000,
          env: {
            ...process.env,
            AXE_SCRIPT: fileURLToPath(
              new URL(
                "../../sdk/node_modules/axe-core/axe.min.js",
                import.meta.url,
              ),
            ),
          },
        },
      );
    const profile = JSON.parse(
      readFileSync(join(session, "workspace/project/profile.json")),
    );
    if (!profile.public["matter_portfolio.buyer_findings"]) {
      check("house-signing.mjs", evidence, "prepared", receiver, url);
      check("house-clearance.mjs", evidence, "prepared", url);
    }
    check("house-delivery-access.mjs", "--prepared");
    check("house-sale-audit.mjs", receiver, "--prepared");
    if (process.env.FASTGENTIC_TEST_PACKAGED_GUESTS === "1")
      execFileSync(
        process.execPath,
        [
          "sdk/tests/receiver-recovery.mjs",
          process.env.FASTGENTIC_RETAINED_RUNTIME,
          join(process.env.FASTGENTIC_RELEASE_LIB, "fastgentic-compiler"),
          "target/webchat-providers",
          session,
        ],
        { stdio: "inherit", timeout: 300000 },
      );
  }
} else if (scenario) {
  // Independent test expectations, never loaded by the webchat or gateway.
  assert.deepEqual(people, scenario.participants);
  const axe = createRequire(new URL("../../sdk/package.json", import.meta.url))(
    "axe-core",
  );
  const violations = [];
  const { chromium } = createRequire(
    new URL("../../sdk/package.json", import.meta.url),
  )("playwright");
  const browser =
    handoffBrowser ??
    (await chromium.launch({
      executablePath: process.env.CHROMIUM_PATH,
    }));
  try {
    const context = await browser.newContext();
    context.setDefaultTimeout(60000);
    if (existsSync(checkpoint)) {
      assert.deepEqual(
        await executionPins("Waiting"),
        JSON.parse(readFileSync(checkpoint, "utf8")),
      );
    }
    await context.addInitScript({ content: axe.source });
    for (const [path, person] of people.entries()) {
      const page = await context.newPage();
      let concurrentExecution;
      const race = process.env.FASTGENTIC_TEST_RACE === "1" && scenario.records && !existsSync(checkpoint);
      if (race) {
        const alias = process.env.FASTGENTIC_BROWSER_DEMO + "." + scenario.records.route;
        await page.route(new URL("/invoke/" + alias, url).href, async route => {
          try {
            // Exercise concurrent first delivery, never repeat an approval.
            const replies = await Promise.all([route.fetch({maxRedirects: 0}), route.fetch({maxRedirects: 0})]);
            const [first, duplicate] = await Promise.all(replies.map(async response => {
              assert.equal(response.status(), 200);
              return (await response.json()).execution;
            }));
            assert.ok(first && first === duplicate);
            concurrentExecution = first;
            await route.fulfill({response: replies[0]});
          } catch {
            await route.abort();
          }
        }, { times: 1 });
      }
      page.on("response", (response) => {
        if (!response.ok())
          console.log(
            "Workspace HTTP status",
            path + 1,
            response.status(),
            routeClass(response.url()),
          );
      });
      const button = (name) => page.getByRole("button", { name, exact: true });
      const visible = (name) =>
        page.getByText(name, { exact: true }).first().waitFor();
      const login = async () => {
        await page.goto(url);
        await page
          .getByLabel("Invite code", { exact: true })
          .fill(code(person));
        await button("Open workspace").click();
        await button(entryButton).waitFor();
      };
      const reconnect = async () => {
        await button("Sign out").click();
        await page.getByLabel("Invite code", { exact: true }).waitFor();
        await login();
      };
      const act = async (name) => {
        const control = button(name);
        await control.waitFor();
        if (scenario.confirm.includes(name)) {
          const checkbox = page.getByRole("checkbox");
          assert.ok(await checkbox.evaluate((c) => c.required && !c.checked));
          await checkbox.check();
        }
        await control.click();
      };
      const capture = async (state, target = page) => {
        const page = target;
        const button = (name) =>
          page.getByRole("button", { name, exact: true });
        for (const [device, width, height] of [
          ["desktop", 1440, 960],
          ["mobile", 390, 844],
        ]) {
          await page.setViewportSize({ width, height });
          for (const theme of ["light", "dark"]) {
            const toggle = button("Switch to " + theme + " mode");
            if (await toggle.count()) await toggle.click();
            await page.mouse.move(0, 0);
            await page.evaluate(() => document.fonts.ready);
            assert.ok(
              await page.evaluate(
                () => document.documentElement.scrollWidth <= innerWidth,
              ),
            );
            await page.screenshot({
              path: join(session, [state, device, theme].join("-") + ".png"),
              animations: "disabled",
            });
            const failures = await page.evaluate(async () => {
              const { violations } = await window.axe.run(document, {
                runOnly: {
                  type: "tag",
                  values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"],
                },
              });
              return violations.map(({ id, nodes }) => [
                id,
                nodes.map((n) => n.target),
              ]);
            });
            if (failures.length)
              violations.push({ state, device, theme, failures });
          }
        }
        console.log(
          "Captured and scanned",
          state,
          "in four viewports and themes",
        );
        await button("Switch to light mode").click();
        await page.setViewportSize({ width: 1440, height: 960 });
      };
      if (path === 2) await page.setViewportSize({ width: 390, height: 844 });
      await login();
      if (path === 0) await capture("home");
      for (const [index, task] of scenario.tasks.entries()) {
        if (task.nextPage) await button("Next").click();
        const expand = button("Actions for " + task.row);
        if (index === 0 && path === 0) {
          await button("Open " + task.label + " · " + task.row).click();
          await button(task.actions[0]).waitFor();
          await capture("detail");
          await button("Back to list").click();
        }
        await revealActions(page, task);
        if (index === 0 && scenario.records) {
          const [[owner, execution]] = await executionPins("Waiting", person);
          if (race) {
            assert.equal(concurrentExecution, execution);
            console.log("Concurrent initial submissions returned one execution", path + 1);
          }
          const peer = people[(path + 1) % people.length];
          await verifyPrivateOffer(url, code(owner), code(peer), execution);
          console.log(
            "Verified private offer and rejected cross-participant decision",
            path + 1,
          );
        }
        const decision = reviewer?.decisions[person];
        await act(task.actions[path === 0 || decision ? 1 : 0]);
        if (decision && index === 0) {
          const [label, action] = decision;
          await page
            .getByText(reviewer.waiting, { exact: false })
            .first()
            .waitFor();
          assert.equal(await button(action).count(), 0);
          const inbox = JSON.parse(readFileSync(new URL(
            "../../examples/" + process.env.FASTGENTIC_BROWSER_DEMO + "/workspace.json", import.meta.url
          ))).assignedInbox;
          if (inbox.discovery) {
            const [[, execution]] = await executionPins("Waiting", person);
            await verifyPrivateOffer(url, code(reviewer.actor), code(person), execution,
              { filter: inbox.discovery, submitter: person });
          }
          const independent = await browser.newContext();
          try {
            await independent.addInitScript({ content: axe.source });
            const openInbox = async () => {
              const tab = await independent.newPage();
              tab.setDefaultTimeout(60000);
              await tab.goto(url);
              await tab
                .getByLabel("Invite code", { exact: true })
                .fill(code(reviewer.actor));
              await tab
                .getByRole("button", { name: "Open workspace", exact: true })
                .click();
              return tab;
            };
            const manager = await openInbox();
            const control = (name) =>
              manager.getByRole("button", { name, exact: true });
            const open = control("Open " + label + " · " + label);
            await open.waitFor();
            let stale;
            if (path === 0) {
              await capture("queue", manager);
              await open.click();
              await control(action).waitFor();
              await capture("decision", manager);
              stale = await openInbox();
              await stale
                .getByRole("button", {
                  name: "Actions for " + label,
                  exact: true,
                })
                .click();
              await stale
                .locator("form")
                .filter({ hasNot: stale.getByRole("button", { name: action }) })
                .getByRole("checkbox")
                .check();
            } else {
              await control("Actions for " + label).click();
            }
            const form = manager
              .locator("form")
              .filter({ has: control(action) });
            const checkbox = form.getByRole("checkbox");
            assert.ok(await checkbox.evaluate((c) => c.required && !c.checked));
            await checkbox.check();
            await control(action).click();
            await manager
              .getByText("Decision recorded · " + label, { exact: true })
              .waitFor();
            await manager
              .getByText("No pending requests.", { exact: true })
              .waitFor();
            if (stale) {
              const denied = stale.waitForResponse(
                (response) =>
                  new URL(response.url()).pathname === "/presentation-action",
              );
              await stale
                .locator("form")
                .filter({ has: stale.getByRole("checkbox", { checked: true }) })
                .getByRole("button")
                .click();
              assert.equal((await denied).status(), 422);
              await stale.getByText(/Decision unconfirmed/).waitFor();
              console.log("Rejected conflicting decision from stale tab");
            }
            console.log("Verified independent decision", action);
          } finally {
            await independent.close();
          }
          // One traveller stays signed in and checks again, the other
          // restores the case in a new session.
          if (path === 0) await expand.click();
          else await reconnect();
          await expand.click();
        } else if (path !== 0 && !decision) {
          await button(task.actions[2]).waitFor();
          if (index === 0 && path === 1) {
            await reconnect();
            await visible(task.stage);
            await expand.click();
            await button(task.actions[2]).waitFor();
            await capture("review");
          }
          await act(task.actions[path === 1 ? 2 : 3]);
        }
        await page
          .getByText(task.outcomes[path], { exact: false })
          .first()
          .waitFor();
      }
      await reconnect();
      await page
        .getByText(scenario.tasks[0].outcomes[path], { exact: false })
        .first()
        .waitFor();
      await page.close();
      console.log("Verified decisions and reconnect for participant", path + 1);
    }
    await context.close();
    // Independent read-only observer. The signed flow alone chooses and writes outcomes.
    if (scenario.records) {
      const { DatabaseSync } = await import("node:sqlite");
      assert.ok(
        Number.isInteger(ports.peer) && ports.peer > 0,
        "Missing supervised peer",
      );
      {
        const ledger = new DatabaseSync(
          join(session, "workspace/peer/state/executions.sqlite"),
          { readOnly: true },
        );
        try {
          const calls = ledger
            .prepare(
              `SELECT json_extract(record, '$.output_json') AS output
             FROM executions WHERE status = 'Completed'
             AND json_extract(record, '$.route') = 'mcp'
             AND json_extract(record, '$.actor') = 'transport'`,
            )
            .all()
            .map((row) => {
              const calls = JSON.parse(row.output)?.calls ?? 0;
              assert.ok(Number.isSafeInteger(calls) && calls >= 0);
              return calls;
            });
          assert.equal(
            calls.reduce((sum, n) => sum + n, 0),
            people.length,
          );
          console.log(
            "Verified aggregate MCP tool calls across participants",
            people.length,
          );
        } finally {
          ledger.close();
        }
      }
      if (existsSync(checkpoint)) {
        assert.deepEqual(
          await executionPins("Completed"),
          JSON.parse(readFileSync(checkpoint, "utf8")),
        );
        console.log(
          "Verified retained execution IDs and signed application digests after restart",
        );
      }
      if (process.env.FASTGENTIC_TEST_REPLAY === "1") {
        const { verifyAssignmentReplay } = await import("../../sdk/tests/assignment-replay.mjs");
        await verifyAssignmentReplay(session, url, scenario.records.route, people, code);
      }
      const { namespace, entity, rows, fields, expected } = scenario.records;
      for (const name of [namespace, entity, ...fields])
        assert.match(name, /^[a-z][a-z0-9_]{0,19}$/);
      const prefix = "fg" + namespace.length + namespace;
      const db = new DatabaseSync(
        join(session, "workspace/project/records/business.sqlite"),
        {
          readOnly: true,
        },
      );
      try {
        const recordFields = fields.map((name) => "c_" + name);
        const values = db
          .prepare(
            `SELECT ${recordFields.join(",")} FROM ${prefix}_e_${entity} ORDER BY principal`,
          )
          .all();
        assert.deepEqual(
          values.map((row) => recordFields.map((key) => row[key])),
          expected,
        );
        const actual = db
          .prepare(
            `SELECT tenant, principal, c_status, c_revision, c_finalized
           FROM ${prefix}_e_${entity} ORDER BY principal`,
          )
          .all();
        assert.deepEqual(
          actual.map((r) => [
            r.tenant,
            r.principal,
            r.c_status,
            r.c_revision,
            r.c_finalized,
          ]),
          rows,
        );
        const outcome = scenario.records.outcome;
        if (outcome) {
          for (const key of [outcome.entity, ...outcome.fields])
            assert.match(key, /^[a-z][a-z0-9_]{0,19}$/);
          const columns = outcome.fields.map((key) => "c_" + key);
          const decisions = db
            .prepare(
              `SELECT tenant, principal, c_finalized, c_revision, ${columns.join(",")}
             FROM ${prefix}_e_${outcome.entity} ORDER BY principal`,
            )
            .all();
          assert.deepEqual(
            decisions.map((row) => [
              row.tenant,
              row.principal,
              row.c_finalized,
              row.c_revision,
              ...columns.map((column) => row[column]),
            ]),
            outcome.rows.map(([actor, ...values]) => [
              "local",
              actor,
              1,
              1,
              ...values,
            ]),
          );
          console.log("Verified finalized outcomes", decisions.length);
        }
        const receipts = db
          .prepare(
            `SELECT tenant, principal, COUNT(*) AS count FROM ${prefix}_outbox
           GROUP BY tenant, principal ORDER BY principal`,
          )
          .all();
        assert.deepEqual(
          receipts.map((r) => [r.tenant, r.principal, r.count]),
          rows.map(([tenant, actor, , revision]) => [tenant, actor, revision]),
        );
        console.log(
          "Verified record revisions and transaction receipts for",
          rows.length,
          "participants",
        );
      } finally {
        db.close();
      }
    }
    assert.deepEqual(violations, []);
    console.log(
      "Verified isolated paths and restored decisions",
      people.length * scenario.tasks.length,
    );
  } finally {
    await browser.close();
  }
  console.log("Closed isolated browser");
} else {
  assert.deepEqual(people, ["alex_morgan", "mina_lee"]);
  const { chromium } = createRequire(
    new URL("../../sdk/package.json", import.meta.url),
  )("playwright");
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
  });
  try {
    const context = await browser.newContext();
    context.setDefaultTimeout(120000);
    for (const person of people) {
      const page = await context.newPage();
      const button = (name) => page.getByRole("button", { name, exact: true });
      const commit = async (name) => {
        await button(name).waitFor();
        await page.getByRole("checkbox").check();
        await button(name).click();
      };
      let execution;
      // Observe just the first invoice ID in the owning page. Chromium can
      // evict DevTools response bodies even before waitForResponse resolves.
      // Clone the actual fetch response without intercepting or replaying a POST.
      if (person === "alex_morgan") {
        await page.exposeFunction("__observeInvoice", (id) => {
          if (typeof id === "string" && id.length <= 256) execution ??= id;
        });
        await page.addInitScript(() => {
          const original = window.fetch;
          window.fetch = async function (...args) {
            const response = await original.apply(this, args);
            const [request, options] = args;
            const method = options?.method ?? request?.method ?? "GET";
            if (
              method.toUpperCase() === "POST" &&
              response.url.startsWith(location.origin + "/invoke/invoice.") &&
              response.status === 200
            ) {
              const receipt = await response.clone().json();
              await window.__observeInvoice(receipt.execution);
            }
            return response;
          };
        });
      }
      await page.goto(url);
      await page.getByLabel("Invite code", { exact: true }).fill(code(person));
      await button("Open workspace").click();
      const [response] = await Promise.all([
        page.waitForResponse(
          (r) =>
            r.request().method() === "POST" &&
            r.url().startsWith(url + "/invoke/invoice."),
        ),
        button("Actions for Northbank Print").click(),
      ]);
      assert.equal(response.status(), 200);
      await button("Release to payment queue").waitFor();
      if (person === "alex_morgan") {
        assert.ok(
          typeof execution === "string" && execution.length > 0,
          "missing invoice execution",
        );
        await verifyJournalRevocation(
          url,
          code(person),
          code("mina_lee"),
          execution,
        );
        await commit("Release to payment queue");
        await button("Schedule for 29 Dec").waitFor();
        await button("Open C 4831 · Noor Hamid").click();
        await commit("Record consent");
        await button("Confirm identity").waitFor();
      } else {
        assert.equal(await button("Schedule for 29 Dec").count(), 0);
      }
    }
  } finally {
    await browser.close();
  }
}

finishBrowserCheck();
