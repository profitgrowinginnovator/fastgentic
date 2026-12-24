// Test-only participant clients. Use a fresh synthetic inbox with delegation
// granted to bob for invoice alone. No changing production bindings or stores.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { FastgenticClient } from "../packages/client/dist/index.js";

const root = process.argv[2];
const { ports } = JSON.parse(readFileSync(join(root, "website-launch.json")));
assert(
  Number.isInteger(ports.website) &&
    ports.website > 1024 &&
    ports.website < 65536,
);
const endpoint = "http://127.0.0.1:" + ports.website;
async function token(actor) {
  const invite = readFileSync(
    join(root, "credentials/website", actor),
    "utf8",
  ).trim();
  const response = await fetch(endpoint + "/local-access-token", {
    method: "POST",
    redirect: "error",
    body: "{}",
    signal: AbortSignal.timeout(30000),
    headers: {
      "Content-Type": "application/json",
      Authorization: "Bearer " + invite,
    },
  });
  assert.equal(response.status, 200);
  const { access_token } = await response.json();
  assert.equal(typeof access_token, "string");
  return access_token;
}
async function login(actor) {
  const access_token = await token(actor);
  return new FastgenticClient({
    endpoint,
    allowLocalHttp: true,
    getAccessToken: async () => access_token,
  });
}
const start = { history: false, page: 0, task: null };
const offers = (screen, label) =>
  screen.actions.filter((action) => action.label === label);
const submit = (client, queue, screen, label, text) => {
  const actions = offers(screen, label);
  assert.equal(actions.length, 1, label);
  return client.workScreen([queue], screen.page, {
    reference: actions[0].reference,
    text,
  });
};
const update = async (actor, change, status = 200) => {
  const res = await fetch(endpoint + "/workforce/review", {
    method: "POST",
    redirect: "error",
    signal: AbortSignal.timeout(30000),
    headers: {
      "Content-Type": "application/json",
      Authorization: "Bearer " + (await token(actor)),
    },
    body: JSON.stringify({ work: "directory_change", change }),
  });
  assert.equal(res.status, status, actor + " " + change.op);
  return res.json();
};

const bob = await login("bob");
if (process.argv.includes("--resume-changes")) {
  const { erin, fran } = JSON.parse(
    readFileSync(process.argv[process.argv.indexOf("--resume-changes") + 1]),
  );
  for (const client of [bob, await login("carol")]) {
    const page = await client.workScreen(["@authorized"], start);
    assert.equal(offers(page, "Open & claim").length, 0);
    assert.equal(offers(page, "Review request").length, 0);
    assert(!JSON.stringify(page).includes(erin.subject));
    const history = await client.workScreen(["invoice"], {
      ...start,
      history: true,
    });
    assert.equal(offers(history, "View decision").length, 1);
  }
  assert.equal((await update("erin", erin)).affected, 1);
  assert.equal((await update("fran", fran)).affected, 1);
  console.log(
    "Restart retained clearance changes, receipts and invoice history.",
  );
  process.exit(0);
}
if (process.argv.includes("--discover")) {
  const catalog = await bob.workScreen(["@authorized"], start);
  assert.equal(offers(catalog, "Open & claim").length, 2);
}
const initial = await bob.workScreen(["invoice"], start);
const held = await submit(bob, "invoice", initial, "Open & claim");
assert.equal(offers(held, "Approve").length, 1);
await submit(bob, "invoice", held, "Reassign", "carol");
await assert.rejects(submit(bob, "invoice", held, "Approve"), { status: 422 });
const former = await login("bob");
// Reassignment moves decision authority. Bob still has case clearance.
const visible = await former.workScreen(["invoice"], start);
assert.equal(offers(visible, "Open & claim").length, 0);
const readOnly = await submit(former, "invoice", visible, "Review request");
assert.equal(readOnly.page.task, held.page.task);
for (const label of ["Approve", "Reject", "Reassign"])
  assert.equal(offers(readOnly, label).length, 0, label);
const carol = await login("carol");
const moved = await carol.workScreen(["invoice"], start);
const detail = await submit(carol, "invoice", moved, "Review request");
assert.equal(detail.page.task, held.page.task);
assert.equal(offers(detail, "Approve").length, 1);
assert.equal(offers(detail, "Reassign").length, 0);
// A captured delegation reference cannot be reused by another reviewer.
const transfer = offers(held, "Reassign")[0].reference;
await assert.rejects(
  carol.workScreen(["invoice"], detail.page, {
    reference: transfer,
    text: "dani",
  }),
  { status: 422 },
);
const recorded = await submit(carol, "invoice", detail, "Approve");
assert.equal(offers(recorded, "Approve").length, 0);
const history = await carol.workScreen(["invoice"], {
  ...start,
  history: true,
});
assert.equal(offers(history, "View decision").length, 1);
const next = await former.workScreen(["onboarding"], start);
const other = await submit(former, "onboarding", next, "Open & claim");
assert.equal(offers(other, "Reassign").length, 0);
assert.equal(offers(other, "Approve").length, 1);
await assert.rejects(
  former.workScreen(["onboarding"], other.page, {
    reference: transfer,
    text: "carol",
  }),
  { status: 422 },
);
console.log(
  "Delegated invoice retained. Former approval rejected and onboarding isolated.",
);
if (process.argv.includes("--changes")) {
  const { erin: revoke, fran: supersede } = JSON.parse(
    readFileSync(process.argv[process.argv.indexOf("--changes") + 1]),
  );
  await update("bob", revoke, 422);
  await update("erin", { ...revoke, worker: "carol" }, 422);
  const receipt = await update("erin", revoke);
  assert.equal(receipt.affected, 1);
  assert.deepEqual(await update("erin", revoke), receipt);
  const hidden = async (client, previous) => {
    const page = await client.workScreen(["@authorized"], start);
    assert.equal(offers(page, "Open & claim").length, 0);
    assert.equal(offers(page, "Review request").length, 0);
    assert(!JSON.stringify(page).includes(revoke.subject));
    await assert.rejects(client.workScreen(["onboarding"], previous.page), {
      status: 422,
    });
    await assert.rejects(submit(client, "onboarding", previous, "Approve"), {
      status: 422,
    });
    return page;
  };
  const empty = await hidden(former, other);
  const offered = await carol.workScreen(["onboarding"], start);
  const newOwner = await submit(carol, "onboarding", offered, "Open & claim");
  assert.equal(newOwner.page.task, other.page.task);
  await update("erin", supersede, 422);
  await update("fran", { ...supersede, preview: "different" }, 422);
  const replaced = await update("fran", supersede);
  assert.equal(replaced.affected, 1);
  assert.deepEqual(await update("fran", supersede), replaced);
  assert.deepEqual(await hidden(carol, newOwner), empty);
  assert.deepEqual(
    await (await login("carol")).workScreen(["@authorized"], start),
    empty,
  );
  assert.equal(
    offers(
      await former.workScreen(["invoice"], { ...start, history: true }),
      "View decision",
    ).length,
    1,
  );
  console.log(
    "Live clearance revoked, work reclaimed and superseded evidence blocked.",
  );
}
