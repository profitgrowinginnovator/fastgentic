import { chromium } from "playwright";
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";

// Run only with the isolated synthetic review profile, from the repository root.
const port = process.env.DESK_PORT || "49422";
assert.match(port, /^[1-9][0-9]{0,4}$/);
const base = "http://127.0.0.1:" + port;
assert.ok(["start", "resume", "verify"].includes(process.env.STAGE));
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
});
const ctx = await browser.newContext({
  viewport: { width: 1440, height: 992 },
});
const p = await ctx.newPage();
const btn = (name) => p.getByRole("button", { name, exact: true });
const shown = (text) => p.getByText(text, { exact: true }).first().waitFor();
p.setDefaultTimeout(25000);
let opens = 0,
  lookups = 0;
p.on("request", (req) => {
  const path = new URL(req.url()).pathname;
  if (/^\/invoke\/(invoice|onboarding)\./.test(path)) opens++;
  if (path.startsWith("/assignment/")) lookups++;
});
p.on("response", (r) => {
  if (!r.ok()) console.error("HTTP", r.status(), new URL(r.url()).pathname);
});
async function login(second = false) {
  const count = opens,
    before = lookups;
  await p.goto(base);
  await p
    .getByLabel("Invite code", { exact: true })
    .fill(
      readFileSync(
        (process.env.DESK_FIXTURE ?? "target/durable") +
          "/" +
          (second ? "second-invitation" : "invitation"),
        "utf8",
      ),
    );
  await btn("Open workspace").click();
  await btn("Actions for Northbank Print").waitFor();
  assert.equal(lookups - before, 8);
  assert.equal(opens, count);
}
const exit = async () => {
  await btn("Sign out").click();
  await p.getByLabel("Invite code", { exact: true }).waitFor();
};
const action = async (name) => {
  await btn(name).waitFor();
  await p.getByRole("checkbox").check();
  await btn(name).click();
};
const screenshot = async (name) =>
  p.screenshot({ path: "target/pc15/" + name + ".png" });
try {
  await login();
  if (process.env.STAGE === "start") {
    await btn("Actions for Northbank Print").click();
    await action("Release to payment queue");
    await btn("Schedule for 29 Dec").waitFor();
    await btn("Open C 4831 · Noor Hamid").click();
    await action("Record consent");
    await btn("Confirm identity").waitFor();
    const started = opens;
    await p.reload();
    await p.getByLabel("Invite code", { exact: true }).waitFor();
    assert.equal(
      await p.evaluate(() => localStorage.length + sessionStorage.length),
      0,
    );
    assert.equal(opens, started);
    await login();
    await shown("Identity check");
    await shown("Payment scheduling");
    assert.equal(opens, started);
    console.log(
      "Reload required a fresh sign-in and restored both stages without starting work.",
    );
    await exit();
    await login();
    await shown("Identity check");
    await shown("Payment scheduling");
    await screenshot("restored");
    await exit();
    await login(true);
    assert.equal(
      await p.getByText("Payment scheduling", { exact: true }).count(),
      0,
    );
    assert.equal(
      await p.getByText("Identity check", { exact: true }).count(),
      0,
    );
    await btn("Actions for Northbank Print").click();
    await btn("Release to payment queue").waitFor();
    console.log(
      "Restored two waiting assignments. Second participant saw fresh work.",
    );
  } else if (process.env.STAGE === "resume") {
    await shown("Payment scheduling");
    await shown("Identity check");
    await btn("Actions for Northbank Print").click();
    await btn("Schedule for 29 Dec").click();
    await shown("Scheduled for 29 Dec · batch AP-2912");
    await btn("Actions for Noor Hamid").click();
    await btn("Confirm identity").click();
    await btn("Confirm address").click();
    await shown("Checks complete · ready for handover");
    await exit();
    await login();
    await shown("Scheduled for 29 Dec · batch AP-2912");
    await shown("Checks complete · ready for handover");
    await screenshot("completed");
    assert.equal(opens, 2);
    console.log(
      "After restart, both flows completed and saved receipts survived a new login.",
    );
  } else {
    await shown("Scheduled for 29 Dec · batch AP-2912");
    await shown("Checks complete · ready for handover");
    assert.equal(opens, 0);
    console.log(
      "Both saved outcomes are visible without invoking either assignment.",
    );
  }
} catch (error) {
  console.error(
    error.name,
    "during",
    process.env.STAGE,
    "at",
    error.stack
      ?.split("\n")
      .find((line) => line.includes("durable-workspace.mjs")),
  );
  process.exitCode = 1;
} finally {
  await browser.close();
}
