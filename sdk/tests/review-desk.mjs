// Browser-only acceptance client for the signed synthetic review desk.
import { chromium } from "playwright";
import fs from "node:fs";
import assert from "node:assert/strict";
const [url, invitation, axe, directory, alternate, recovery] = process.argv.slice(2);
// Persistent desks need independent synthetic principals for incompatible
// outcomes and interrupted reads. The legacy ephemeral fixture takes one.
assert.equal(Boolean(alternate), Boolean(recovery));
const invitations = [invitation, alternate ?? invitation, recovery ?? invitation];
let session = 0;
assert.match(url, /^http:\/\/127\.0\.0\.1:[0-9]+\/?$/);
const out = directory + "/screens";
fs.mkdirSync(out, { recursive: true });
const b = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH });
try {
  const errors = [];
  const p = await b.newPage({ viewport: { width: 1440, height: 900 } });
  p.setDefaultTimeout(30000);
  p.on("pageerror", () => errors.push("Browser error"));
  const btn = (name) => p.getByRole("button", { name, exact: true }),
    wait = (ms) => p.waitForTimeout(ms);
  await p.addInitScript({ path: axe });
  await p.goto(url);
  assert.equal(new URL(p.url()).origin, new URL(url).origin);
  const invite = p.getByLabel("Invite code", { exact: true });
  const login = async () => {
    await invite.waitFor();
    assert.equal(await p.locator("input[type=file]").count(), 0);
    await invite.fill(fs.readFileSync(invitations[session++], "utf8").trim());
    await invite.press("Enter");
    await btn("Actions for Northbank Print").waitFor({timeout:90000});
  };
  await login();
  const capture = async (name) =>
    p.screenshot({ path: out + "/" + name + ".png", animations: "disabled" });
  await p
    .getByText("Loading matters…")
    .waitFor({ timeout: 3500 })
    .then(() => capture("loading"))
    .catch(() => console.log("loading transient"));
  const cases = [
    [
      "match",
      "INV 3048",
      "Northbank Print",
      ["Release to payment queue", "Ready for the 29 Dec payment run"],
      ["Query receipt", "On hold for warehouse confirmation"],
    ],
    [
      "variance",
      "INV 7716",
      "Ashdown Logistics",
      ["Request £456 credit", "Credit requested · payment on hold"],
      ["Refer to buyer", "Awaiting amended order from procurement"],
    ],
    [
      "duplicate",
      "INV 1029",
      "Kestrel Office",
      ["Link duplicate", "Duplicate linked to KO-1029 · no second payment"],
      ["Investigate receipt", "Blocked for a second delivery check"],
    ],
    [
      "bank",
      "INV 5182",
      "Fenland Electrical",
      ["Request callback", "Paused for supplier verification"],
      [
        "Flag suspicious change",
        "Escalated to financial controls · payment frozen",
      ],
    ],
    [
      "consent",
      "C 4831",
      "Noor Hamid",
      ["Record consent", "Consent recorded · identity check pending"],
      ["Record refusal", "Consent withheld · application paused"],
    ],
    [
      "address",
      "C 4822",
      "Maya Bennett",
      [
        "Request new proof",
        "Waiting for a recent statement at the York address",
      ],
      ["Arrange support", "Referred for assisted verification"],
    ],
    [
      "ownership",
      "C 4819",
      "Wren Marine Ltd",
      ["Request declaration", "Waiting for a complete ownership schedule"],
      ["Refer to specialist", "Specialist review pending · activation blocked"],
    ],
    [
      "finish",
      "C 4806",
      "Elliot Shaw",
      ["Accept evidence", "Checks complete · ready for account setup"],
      ["Reopen checks", "Returned to identity review"],
    ],
  ];

  const data = [];

  const shot = async (name, check = true) => {
    await p.evaluate(() => document.fonts.ready);
    await wait(500);
    const wrapped = await p.locator(".fg-row-menu button:visible").evaluateAll(buttons =>
      buttons.some(button => {
        const range = document.createRange();
        range.selectNodeContents(button.firstChild);
        return range.getClientRects().length > 1 || button.scrollWidth > button.clientWidth;
      })
    );
    assert.equal(wrapped, false, "Wrapped action control in " + name);
    const a = await p.screenshot({
      path: out + "/" + name + ".png",
      animations: "disabled",
    });
    const same = a.equals(await p.screenshot({ animations: "disabled" }));
    const width = await p.evaluate(
      () => document.documentElement.scrollWidth - innerWidth,
    );
    const issues = check
      ? await p.evaluate(async () =>
          (
            await axe.run(document, {
              runOnly: {
                type: "tag",
                values: ["wcag2a", "wcag2aa", "wcag21aa"],
              },
            })
          ).violations.map((v) => ({
            id: v.id,
            impact: v.impact,
            count: v.nodes.length,
            targets: v.nodes.slice(0, 2).map((n) => n.target),
          })),
        )
      : [];
    data.push({ name, width, same, check, issues });
    fs.writeFileSync(
      directory + "/accessibility.json",
      JSON.stringify(data, null, 2),
    );
  };
  const show = async (name, locator) => {
    for (const [width, height] of [
      [1440, 900],
      [1024, 768],
      [390, 844],
      [320, 760],
    ]) {
      await p.setViewportSize({ width, height });
      if (locator)
        await locator.evaluate((el) => el.scrollIntoView({ block: "center" }));
      await shot(name + "-" + width + "-light");
      await btn("Switch to dark mode").click();
      await shot(name + "-" + width + "-dark");
      await btn("Switch to light mode").click();
    }
    await p.setViewportSize({ width: 1440, height: 900 });
  };
  await p
    .getByText("Accounts payable", { exact: true })
    .first()
    .waitFor({ timeout: 90000 });

  const refButton = (ref, name) => btn("Open " + ref + " · " + name);
  const menu = (name) => btn("Actions for " + name);
  const viewport = async (width, height) => {
    await p.setViewportSize({ width, height });
    await wait(180);
  };

  assert.equal(await btn("INV 3048").count(), 0);
  assert.equal(await p.locator("table button.fg-open-record").count(), 4);
  assert.equal(
    await p.locator(".live-brand img").evaluate((e) => e.naturalWidth),
    1254,
  );
  await show("desk");
  for (const title of ["Accounts payable", "Customer onboarding"]) {
    const nav = p.getByRole("navigation", { name: title + " pages" });
    await nav.getByRole("combobox").selectOption("2");
    await nav.getByRole("button", { name: "Next" }).click();
    await nav.getByRole("button", { name: "Page 2" }).waitFor();
    assert.equal(
      await nav
        .getByRole("button", { name: "Page 2" })
        .getAttribute("aria-current"),
      "page",
    );
    assert.equal(
      await nav.getByRole("button", { name: "Next" }).isDisabled(),
      true,
    );
    assert.match(await nav.innerText(), /3–4 of 4/);
    await nav.evaluate((el) => el.scrollIntoView({ block: "center" }));
    await shot("paging-" + title.split(" ")[0]);
    await nav.getByRole("button", { name: "Previous" }).click();
    assert.equal(
      await nav.getByRole("button", { name: "Previous" }).isDisabled(),
      true,
    );
    await nav.getByRole("combobox").selectOption("4");
    assert.equal(await nav.getByRole("button").count(), 0);
    await nav.getByRole("combobox").selectOption("2");
  }
  console.log("PASS two independent local pagers");
  const next = {
    match: ["Payment scheduling", "Schedule for 29 Dec", "Scheduled for 29 Dec · batch AP-2912"],
    variance: ["Credit note review", "Apply £456 credit", "Credit applied · £9,120 due"],
    bank: ["Callback review", "Block changed account", "Account change blocked · payment frozen"],
    consent: ["Identity check", "Confirm identity", "Checks complete · ready for handover"],
    address: ["Address check", "Accept statement", "Address verified · ready for final review"],
    ownership: ["Ownership review", "Confirm ownership", "Owners recorded · screening queued"],
    finish: ["Account setup", "Confirm handover", "Handed to account services"],
  };
  const restart = async () => {
    await btn("Sign out").click();
    await login();
  };
  for (let i = 0; i < 2; i++) {
    if (i) await restart();
    for (let [k, ref, name, ...choices] of cases) {
      const [label, expected] = choices[i];
      const pager = p.getByRole("navigation", {
        name:
          (ref.startsWith("INV") ? "Accounts payable" : "Customer onboarding") +
          " pages",
      });
      await pager
        .getByRole("button", {
          name:
            "Page " +
            (["duplicate", "bank", "ownership", "finish"].includes(k) ? 2 : 1),
        })
        .click();
      await menu(name).waitFor();
      if (i === 1) {
        if (k === "variance" || k === "ownership") {
          await viewport(390, 844);
          await refButton(ref, name).scrollIntoViewIfNeeded();
          const box = await p
            .getByText(name, { exact: true })
            .first()
            .boundingBox();
          await p.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
        } else {
          await refButton(ref, name).focus();
          await p.keyboard.press("Enter");
        }
        await btn("Back to list").waitFor();
      } else {
        await menu(name).click();
      }
      const note = k === "bank" || k === "ownership";
      if (note) {
        await p
          .getByText(i ? "Escalate for review" : "Request evidence", {
            exact: true,
          })
          .click();
        const input = p.getByLabel(
          i ? "Reason for escalation" : "Evidence requested",
          { exact: true },
        );
        await input.fill("   ");
        assert.equal(await input.evaluate((e) => e.checkValidity()), false);
        await input.fill(
          k === "bank"
            ? i
              ? "New account"
              : "Supplier directory check"
            : i
              ? "Ownership incomplete"
              : "Register for remaining 30%",
        );
        // Move keyboard focus off the edit caret before pixel comparisons.
        await input.press("Tab");
        assert.equal(await input.evaluate(e => e === document.activeElement), false);
      }
      await btn(label).waitFor();
      if (!i && ["match", "consent", "finish"].includes(k))
        await p.getByRole("checkbox").check();
      if (!i && ["variance", "ownership"].includes(k))
        await show(k + "-inline", btn(label));
      if (i === 1 && ["variance", "ownership", "consent"].includes(k))
        await show(k + "-detail");
      if (!i && ["ownership", "consent"].includes(k)) await viewport(390, 844);
      await btn(label).evaluate((el) => el.scrollIntoView({ block: "center" }));
      await shot(k + (i ? "-detail" : "-actions"));
      await btn(label).click();
      const follow = i ? undefined : next[k];
      const outcome = follow?.[2] ?? expected;
      const text = value => p.getByText(value, {exact:true}).first();
      if (follow) {
        await btn(follow[1]).waitFor();
        await text(follow[0]).waitFor();
        assert.equal(await btn(label).count(), 0);
        await shot(k + "-follow");
        await refButton(ref, name).click();
        await btn(follow[1]).waitFor();
        await text(follow[0]).waitFor();
        await btn("Back to list").click();
        await text(follow[0]).waitFor();
        await menu(name).click();
        if (k === "consent") {
          // Drop only the presentation read after the real decision commits.
          // Reopening must recover without redelivering the action or displaying stale evidence.
          await btn(follow[1]).waitFor();
          await p.route("**/presentation", route => route.abort(), { times: 1 });
          await btn(follow[1]).click();
          await p.getByText(/Decision could not be confirmed/).waitFor();
          await menu(name).click();
          await menu(name).click();
          await btn("Confirm address").waitFor();
          await menu(name).click();
          await menu(name).click();
          await btn("Confirm address").waitFor();
          assert.equal(await p.getByText("Identity check", { exact: true }).count(), 0);
          await text("Address check").waitFor();
          await shot("address-check");
          await btn("Confirm address").click();
        } else {
          await btn(follow[1]).click();
        }
      }
      await text(outcome).waitFor();
      assert.equal(await btn(label).count(), 0);
      console.log("VERIFIED", i ? "detail" : "inline", ref, label, outcome);
      if (!i) {
        await shot(k + "-receipt");
        await refButton(ref,name).click();
        await btn("Back to list").waitFor();
        await text(outcome).waitFor();
        assert.equal(await btn(label).count(), 0);
      }
      await viewport(1440, 900);
      await btn("Back to list").click();
      await text(outcome).waitFor();
    }
  }
  await restart();
  await p
    .getByRole("navigation", { name: "Accounts payable pages" })
    .getByRole("button", { name: "Page 1" })
    .click();

  const issued = [];
  p.on("request", (req) => {
    if (new URL(req.url()).pathname === "/invoke/invoice.match")
      issued.push(req.headers()["idempotency-key"]);
  });
  const row = btn("Open INV 3048 · Northbank Print"),
    firstMenu = btn("Actions for Northbank Print");
  await row.waitFor({ timeout: 90000 });
  await p.context().setOffline(true);
  await firstMenu.click();
  await p.getByText(/Actions unavailable/).waitFor();
  await p.context().setOffline(false);
  await firstMenu.click();
  await firstMenu.click();
  await btn("Query receipt").waitFor({ timeout: 30000 });
  assert.equal(issued.length, 2);
  assert.ok(issued[0]);
  assert.equal(issued[0], issued[1]);
  await row.click();
  await btn("Back to list").waitFor();
  await btn("Query receipt").waitFor();
  assert.equal(issued.length, 2);
  console.log(
    "PASS offline action, deliberate retry with stable key, open via same task",
  );
  await btn("Back to list").click();
  await row.waitFor();
  await p.setViewportSize({ width: 390, height: 844 });
  await p
    .locator(".fg-row-menu button")
    .first()
    .evaluate((el) => el.click());
  await row.evaluate((el) => el.click());
  await btn("Back to list").click();
  await btn("Open INV 7716 · Ashdown Logistics").click();
  await btn("Refer to buyer").waitFor({ timeout: 30000 });
  await wait(700);
  assert.equal(await btn("Query receipt").count(), 0);
  console.log("PASS earlier open cannot supersede later selection");
  await btn("Back to list").click();
  await btn("Actions for Ashdown Logistics").click();
  await btn("Refer to buyer").waitFor();
  await btn("Refer to buyer").evaluate((el) =>
    el.scrollIntoView({ block: "center" }),
  );

  const [header, main, secondary] = await Promise.all(
    [
      p.locator(".thread-header h1"),
      btn("Request £456 credit"),
      btn("Refer to buyer"),
    ].map((el) => el.boundingBox()),
  );
  assert.equal(main.x, secondary.x);
  assert.equal(main.width, secondary.width);
  assert.ok(header.y >= (await p.locator(".live-header").boundingBox()).height);
  await p.setViewportSize({ width: 1440, height: 900 });
  await p
    .getByRole("navigation", { name: "Accounts payable pages" })
    .getByRole("button", { name: "Page 2" })
    .click({ timeout: 90000 });
  await btn("Open INV 5182 · Fenland Electrical").waitFor({ timeout: 45000 });
  await p.context().setOffline(true);
  await btn("Open INV 5182 · Fenland Electrical").click();
  await btn("Retry").first().waitFor();
  await capture("offline");
  await p.context().setOffline(false);
  await btn("Retry").first().focus();
  await p.keyboard.press("Enter");
  await p
    .getByText("Request evidence", { exact: true })
    .click({ timeout: 45000 });
  await btn("Request callback").click();
  const field = p.getByLabel("Evidence requested", { exact: true });
  if (await field.evaluate((e) => e.validity.valid))
    throw Error("empty allowed");
  await field.fill("   ");
  if (await field.evaluate((e) => e.validity.valid))
    throw Error("blank allowed");
  await field.fill("Confirm through directory");
  await btn("Request callback").click();
  await btn("Request further checks").click();
  await p
    .getByText("Awaiting further checks", { exact: true })
    .waitFor({ timeout: 30000 });
  await btn("Sign out").click();
  await btn("Open workspace").waitFor();
  await capture("sign-in");
  console.log("offline retry, keyboard, required notes, sign-out passed");
  const authChecks = [];
  for (const w of [1440, 390, 320])
    for (const colorScheme of ["light", "dark"]) {
      await p.setViewportSize({ width: w, height: w === 1440 ? 900 : 844 });
      await p.emulateMedia({ colorScheme });
      await wait(200);
      await capture("local-" + w + "-" + colorScheme);
      const report = await p.evaluate(async () => ({
        overflow: document.documentElement.scrollWidth - innerWidth,
        violations: (
          await axe.run(document, {
            runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21aa"] },
          })
        ).violations.map((v) => v.id),
      }));
      authChecks.push({ w, colorScheme, ...report });
    }
  console.log(JSON.stringify(authChecks));
  fs.writeFileSync(
    "target/auth-a11y.json",
    JSON.stringify(authChecks, null, 2),
  );
  assert.equal((await invite.inputValue()).length, 0);
  await p.locator("input[name=invitation]").fill("invalid");
  await btn("Open workspace").click();
  await p.getByRole("alert").waitFor();
  console.log("Rejected malformed local invitation");
  await invite.fill("f".repeat(64));
  await btn("Open workspace").click();
  await p.getByText(/Couldn’t sign in/).waitFor();
  console.log("Rejected unissued local invitation");

  assert.deepEqual(errors, []);
  assert.ok(authChecks.every((c) => !c.overflow && c.violations.length === 0));
  assert.ok(data.every((c) => !c.width && c.same && c.issues.length === 0));
  console.log("COMPLETE", data.length);
} finally {
  await b.close();
}
