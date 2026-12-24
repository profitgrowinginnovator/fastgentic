// Run against a fresh, isolated installation. Never log credentials or retry an action.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, unlinkSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { checkEntry } from "../../sdk/tests/house-warmup.mjs";
import { verifyJournalRevocation } from "../../sdk/tests/journal-revocation.mjs";

const session = process.argv[2];
const { ports } = JSON.parse(
  readFileSync(join(session, "website-launch.json"), "utf8"),
);
const url = "http://127.0.0.1:" + ports.website;
const directory = join(session, "credentials/website");
const people = readdirSync(directory)
  .filter((x) => x !== "gateway-operator")
  .sort();
const code = (name) => readFileSync(join(directory, name), "utf8").trim();
assert.equal(new Set(people.map(code)).size, people.length);
// Native package qualification creates the same private handoff directory
// as interactive demo run. Public --no-open smoke still checks manual login.
const handoff = join(session, "website.ready.tabs");
if (existsSync(handoff)) {
  const file = join(handoff, "links.json");
  const tickets = JSON.parse(readFileSync(file, "utf8"));
  unlinkSync(file);
  assert.deepEqual(Object.keys(tickets).sort(), people);
  assert.equal(new Set(Object.values(tickets)).size, people.length);
  const { chromium } = createRequire(
    new URL("../../sdk/package.json", import.meta.url),
  )("playwright");
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
  });
  try {
    const context = await browser.newContext();
    context.setDefaultTimeout(180000);
    await Promise.all(
      people.map(async (person) => {
        const page = await context.newPage();
        page.on("response", (response) => {
          if (!response.ok())
            console.log(
              "Automatic sign-in HTTP status",
              person,
              response.status(),
              new URL(response.url()).pathname.split("/")[1],
            );
        });
        const ticket = tickets[person];
        assert.ok(/^[a-f0-9]{64}$/.test(ticket) && ticket !== code(person));
        await page.goto(url + "/#fastgentic-launch=" + ticket).catch(() => {
          throw Error("Private tab failed to open");
        });
        if (ports.receiver)
          await page.getByText("Case overview", { exact: true }).waitFor();
        else
          await page
            .getByRole("button", {
              name: "Actions for Northbank Print",
              exact: true,
            })
            .waitFor();
        assert.ok(!new URL(page.url()).hash);
      }),
    );
    console.log("Automatic participant tabs verified", people.length);
  } finally {
    await browser.close();
  }
}
if (ports.receiver) {
  assert.deepEqual(people, [
    "buyer",
    "buyer_conveyancer",
    "estate_agent",
    "seller",
    "seller_conveyancer",
  ]);
  await checkEntry(url, code("buyer"));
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
      await page.goto(url);
      await page.getByLabel("Invite code", { exact: true }).fill(code(person));
      await button("Open workspace").click();
      const opened = page.waitForResponse((response) =>
        new URL(response.url()).pathname.startsWith("/invoke/invoice."),
      );
      await button("Actions for Northbank Print").click();
      const { execution } = await (await opened).json();
      await button("Release to payment queue").waitFor();
      if (person === "alex_morgan") {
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
