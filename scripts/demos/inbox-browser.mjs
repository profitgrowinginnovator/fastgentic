// One browser context, five independent tabs. Use only with the synthetic team fixture.
import { createRequire } from "node:module";
const { chromium } = createRequire(
  new URL("../../sdk/package.json", import.meta.url),
)("playwright");
import fs from "node:fs";
import assert from "node:assert/strict";
const [dir, axe] = process.argv.slice(2);
const get = (name) => JSON.parse(fs.readFileSync(dir + "/" + name, "utf8"));
const packaged = fs.existsSync(dir + "/website-launch.json");
const service = packaged ? "website" : "desk";
const url =
  "http://127.0.0.1:" +
  get(packaged ? "website-launch.json" : "launch.json").ports[service] +
  "/";
const handoff = service + ".ready.tabs/links.json";
const tickets = fs.existsSync(dir + "/" + handoff) ? get(handoff) : null;
const invitations =
  dir +
  (packaged ? "/credentials/website/" : "/workspace/profile/invitations/");
const names = fs
  .readdirSync(invitations)
  .filter((n) => n !== "gateway-operator")
  .sort();
const code = (name) => fs.readFileSync(invitations + name, "utf8").trim();
assert.equal(names.length, 5);
assert.equal(new Set(names.map(code)).size, 5);
if (tickets) {
  fs.unlinkSync(dir + "/" + handoff);
  assert.deepEqual(Object.keys(tickets).sort(), names);
  assert.equal(new Set(Object.values(tickets)).size, 5);
}
const b = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH });
const ctx = await b.newContext({
  viewport: { width: 1440, height: 900 },
  colorScheme: "light",
});
ctx.setDefaultTimeout(120000);
if (axe) await ctx.addInitScript({ path: axe });
const btn = (p, name) => p.getByRole("button", { name, exact: true });
let pages = [];
async function shot(p, name) {
  await p.evaluate(() => document.fonts.ready);
  const issues = !axe
    ? []
    : await p.evaluate(async () =>
        (
          await window.axe.run(document, {
            runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"],
          })
        ).violations.map((i) => i.id),
      );
  const overflow = await p.evaluate(
    () => document.documentElement.scrollWidth > innerWidth,
  );
  const options = { animations: "disabled", fullPage: true };
  const first = await p.screenshot({
    ...options,
    path: dir + "/" + name + ".png",
  });
  const stable = first.equals(await p.screenshot(options));
  console.log(name, { issues, overflow, stable });
  assert.deepEqual(issues, []);
  assert.ok(!overflow && stable);
}
try {
  pages = await Promise.all(
    names.map(async (actor) => {
      const p = await ctx.newPage();
      if (tickets) {
        await p.goto(url + "#fastgentic-launch=" + tickets[actor]).catch(() => {
          throw Error("Private handoff failed");
        });
      } else {
        await p.goto(url);
        await p.getByLabel("Invite code", { exact: true }).fill(code(actor));
        await btn(p, "Open workspace").click();
      }
      await btn(p, "Work history").waitFor();
      assert.equal(p.url(), url);
      assert.equal(await p.locator(".live-identity").textContent(), actor);
      assert.ok((await p.title()).startsWith(actor));
      assert.equal(
        await p.evaluate(() => localStorage.length + sessionStorage.length),
        0,
      );
      return p;
    }),
  );
  console.log(
    "Five distinct identities in one browser, no persistent browser storage",
  );
  const [a, c, d, e, f] = pages;
  if (tickets) {
    const retry = await ctx.newPage();
    await retry.goto(url + "#fastgentic-launch=" + tickets[names[0]]);
    await retry.getByText(/launch link expired/).waitFor();
    await retry.close();
  }
  await btn(f, "Sign out").click();
  await f.getByLabel("Invite code", { exact: true }).waitFor();
  // Negative UI contract test only. The successful queue path uses real signed output.
  let listRequested = false;
  f.on("request", (request) => {
    if (new URL(request.url()).pathname === "/invoke/review.list")
      listRequested = true;
  });
  await f.route("**/invoke/review.entry", async (route) => {
    const response = await route.fetch();
    const data = await response.json();
    data.output_json = JSON.stringify({ layout: "portfolio" });
    await route.fulfill({ response, json: data });
  });
  await f.getByLabel("Invite code", { exact: true }).fill(code(names[4]));
  await btn(f, "Open workspace").click();
  await f.getByText("Could not load assigned matters.").waitFor();
  assert.equal(listRequested, false);
  console.log(
    "Incompatible layout rejected before list access (injected UI response).",
  );
  await shot(a, "team-desktop");
  await e.setViewportSize({ width: 390, height: 844 });
  await btn(e, "Switch to dark mode").click();
  await shot(e, "team-mobile");
  await Promise.all([a, c].map((p) => btn(p, "Open & claim").first().click()));
  await Promise.all(
    [a, c].map((p) =>
      btn(p, "Approve").or(btn(p, "Reload inbox")).first().waitFor(),
    ),
  );
  const [winner, other] = (await btn(a, "Approve").count()) ? [a, c] : [c, a];
  assert.equal(await btn(other, "Approve").count(), 0);
  await btn(other, "Reload inbox").click();
  await btn(other, "Work history").waitFor();
  assert.equal(await btn(other, "Open & claim").count(), 1);
  console.log(
    "One claim won. The other reviewer reloaded the authoritative inbox.",
  );
  await shot(winner, "team-detail");
  await btn(winner, "Approve").click();
  await btn(winner, "Approve").waitFor({ state: "detached" });
  await btn(other, "Open & claim").click();
  await other.getByText("Reject…", { exact: true }).click();
  await other
    .locator("textarea,input")
    .first()
    .fill("Please confirm the current address.");
  await btn(other, "Reject").click();
  await btn(other, "Reject").waitFor({ state: "detached" });
  await d.waitForTimeout(21000);
  await d.evaluate(() => window.dispatchEvent(new Event("focus")));
  await d.getByText("No items to show.").waitFor();
  await btn(d, "Work history").click();
  await btn(d, "View decision").first().waitFor();
  assert.equal(await btn(d, "View decision").count(), 2);
  await btn(d, "Back to inbox").click();
  await d.getByText("No items to show.").waitFor();
  console.log(
    "Both decisions recorded and the inbox emptied after access-token renewal.",
  );
} catch (error) {
  console.log(
    error.name,
    error.message.split("\n")[0].replace(/[0-9a-f]{64}/g, "[redacted]"),
  );

  process.exitCode = 1;
} finally {
  await b.close();
}
