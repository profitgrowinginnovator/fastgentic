import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { withGateway } from "./browser-session.mjs";

const [directory, phase] = process.argv.slice(2);
if (!directory || !["before-review", "after-review"].includes(phase))
  throw Error(
    "Supply a prepared seller workspace and before-review or after-review",
  );
const work = resolve(directory);
await withGateway(work, "sellerfirm", async (url, browser) => {
  const post = (path, key, input) =>
    fetch(url + path, {
      method: "POST",
      headers: {
        Authorization: "Bearer " + key,
        "Content-Type": "application/json",
      },
      body: JSON.stringify(input),
      signal: AbortSignal.timeout(90000),
    });
  const seed = (role) => readFileSync(join(work, "credentials", role), "utf8");
  for (const role of ["seller", "buyer_firm"]) {
    const response = await post("/local-access-token", seed(role), {});
    assert.equal(response.status, 200);
    const { access_token } = await response.json();
    const denied = await post(
      "/invoke/sellerfirm.contract_reference",
      access_token,
      {
        case_id: "FG-CONV-001",
        version: 1,
      },
    );
    assert.equal(denied.status, 403);
  }
  const page = await browser.newPage();
  page.setDefaultTimeout(120000);
  await page.goto(url);
  await page.getByLabel("Role credential").fill(seed("seller_firm"));
  await page.getByRole("button", { name: "Open workspace" }).click();
  await page.getByRole("button", { name: "Read original draft" }).click();
  const text = (file) =>
    readFileSync(
      new URL("../knowledge/documents/" + file, import.meta.url),
      "utf8",
    ).trim();
  assert.equal(
    (await page.locator("pre").innerText()).trim(),
    text("draft-contract.md"),
  );
  await page.getByRole("button", { name: "Read reference amendment" }).click();
  if (phase === "before-review") {
    await page.getByRole("alert").waitFor();
    assert.equal(await page.locator("pre").count(), 0);
  } else {
    await page
      .getByText("Contract reference versions", { exact: true })
      .waitFor();
    assert.equal(
      (await page.locator("pre").innerText()).trim(),
      text("draft-contract-v2.md"),
    );
  }
  console.log(
    "Verified private contract reference",
    phase,
    "and denied direct seller and buyer-firm access.",
  );
});
