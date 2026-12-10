import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { withGateway } from "./browser-session.mjs";
export async function signExchange(work, shots, request, privateKey) {
  let signed;
  await withGateway(work, "coordinator", async (url, browser) => {
    const page = await (await browser.newContext()).newPage();
    page.setDefaultTimeout(60000);
    const button = (name) => page.getByRole("button", { name, exact: true });
    await page.goto(url);
    await page
      .getByLabel("Role credential")
      .fill(
        readFileSync(join(work, "credentials", request.role + "_firm"), "utf8"),
      );
    await button("Open workspace").click();
    await button("Refresh case").click();
    const sign = button("Sign exchange authority");
    assert.equal(await sign.isDisabled(), true);
    await button("Refresh completion dates").click();
    await page
      .getByText("Agreed completion · case day " + request.due_day, {
        exact: true,
      })
      .waitFor();
    const upload = (q) =>
      page
        .getByLabel("Firm approval request")
        .setInputFiles({
          name: "dossier.json",
          mimeType: "application/json",
          buffer: Buffer.from(JSON.stringify(q)),
        });
    await upload({ ...request, revision: request.revision + 1 });
    await button("Inspect approval request").click();
    await page.getByRole("alert").waitFor();
    assert.equal(await sign.isDisabled(), true);
    await upload(request);
    await button("Inspect approval request").click();
    await page.getByText(request.dossier, { exact: true }).waitFor();
    await page
      .getByLabel("Conveyancer signing key")
      .setInputFiles({
        name: "legal.pk8",
        mimeType: "application/octet-stream",
        buffer: privateKey.export({ format: "der", type: "pkcs8" }),
      });
    await sign.click();
    const link = page.getByRole("link", { name: "Download signed authority" });
    await link.waitFor();
    const urlBlob = await link.getAttribute("href");
    signed = await page.evaluate(
      async (href) => JSON.parse(await (await fetch(href)).text()),
      urlBlob,
    );
    await page.screenshot({
      path: join(shots, request.role + "-exchange-authority.png"),
    });
  });
  return signed;
}
