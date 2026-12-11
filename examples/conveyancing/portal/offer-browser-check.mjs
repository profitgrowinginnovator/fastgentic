import assert from "node:assert/strict";
import { join } from "node:path";
import { readFileSync } from "node:fs";
import { withGateway } from "./browser-session.mjs";
import { processOffer } from "./offer-worker.mjs";

export async function browserDecision(
  work,
  role,
  state,
  privateKey,
  choice,
  shots,
) {
  const dir = join(work, "coordinator");
  assert.equal(
    (await processOffer(dir, state.execution)).subscription,
    role + "_acceptance",
  );
  let result;
  await withGateway(work, "coordinator", async (url, browser) => {
    const ctx = await browser.newContext();
    const page = await ctx.newPage();
    page.setDefaultTimeout(150000);
    page.on("response", (response) => {
      if (response.status() >= 400)
        console.log(
          role,
          "gateway",
          new URL(response.url()).pathname,
          response.status(),
        );
    });
    await page.goto(url);
    await page
      .getByLabel("Role credential")
      .fill(readFileSync(join(work, "credentials", role), "utf8"));
    await page.getByRole("button", { name: "Open workspace" }).click();
    await page.getByRole("button", { name: "Refresh case" }).click();
    await page.getByRole("button", { name: "Check proposed price" }).click();
    const comparison = page.getByRole("region", {
      name: "Compare offer terms",
    });
    await comparison.getByText("£615,000.00", { exact: true }).waitFor();
    assert.deepEqual(await comparison.locator("dd").allTextContents(), [
      "£625,000.00",
      "£615,000.00",
    ]);
    const secret = privateKey.export({ type: "pkcs8", format: "der" });
    const bodies = [];
    page.on("request", (request) => {
      if (request.postData()) bodies.push(request.postData());
    });
    await page.getByLabel("Personal signing key").setInputFiles({
      name: role + ".pk8",
      mimeType: "application/octet-stream",
      buffer: secret,
    });
    await page
      .getByRole("button", {
        name: choice === "accept" ? "Sign acceptance" : "Sign rejection",
      })
      .click();
    await page
      .getByText(/Signed instruction queued/)
      .or(page.getByRole("alert"))
      .first()
      .waitFor();
    assert.equal(
      await page.getByRole("alert").count(),
      0,
      "Price instruction failed before queue acknowledgement",
    );
    const submitted = bodies
      .map((text) => JSON.parse(text))
      .find((b) => typeof b.envelope === "string");
    assert.equal(JSON.parse(submitted.envelope).choice, choice);
    assert.ok(
      !bodies.some(
        (b) =>
          b.includes(secret.toString("base64")) ||
          b.includes(secret.toString("hex")),
      ),
    );
    const checkReceipt = page.getByRole("button", {
      name: "Check instruction delivery",
    });
    await checkReceipt.click();
    await page
      .getByText("Delivery status · queued", { exact: true })
      .waitFor({ timeout: 150000 });
    assert.equal((await processOffer(dir, state.execution)).status, "runnable");
    result = await processOffer(dir, state.execution);
    await checkReceipt.click();
    await page
      .getByText("Delivery status · delivered", { exact: true })
      .waitFor({ timeout: 150000 });
    await page.screenshot({
      path: join(shots, role + "-" + choice + "-offer.png"),
    });
  });
  return result;
}
