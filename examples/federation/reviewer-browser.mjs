import assert from "node:assert/strict";
import { dirname, join } from "node:path";
import { mkdirSync, readFileSync } from "node:fs";
import { withGateway } from "../conveyancing/portal/browser-session.mjs";
export async function reviewInBrowser(buyer, prompt, choice) {
  const workspace = dirname(buyer);
  await withGateway(workspace, "buyerlegal", async (url, browser) => {
    async function signIn(role) {
      const context = await browser.newContext();
      const page = await context.newPage();
      page.setDefaultTimeout(120000);
      await page.goto(url);
      await page
        .getByLabel("Role credential")
        .fill(readFileSync(join(workspace, "credentials", role), "utf8"));
      await page.getByRole("button", { name: "Open workspace" }).click();
      await page.getByRole("heading", { name: "Contract review" }).waitFor();
      return page;
    }
    const peer = await signIn("peer");
    assert.equal(
      await peer
        .getByRole("button", { name: "Check for authorised evidence" })
        .count(),
      0,
    );
    const page = await signIn("reviewer");
    await page
      .getByRole("button", { name: "Check for authorised evidence" })
      .click();
    await page.getByText(prompt.evidence, { exact: true }).waitFor();
    await page.getByText(prompt.reason, { exact: true }).waitFor();
    const screenshots = join(workspace, "screenshots");
    mkdirSync(screenshots, { recursive: true });
    await page.screenshot({
      path: join(screenshots, "buyer-evidence-review.png"),
    });
    await page
      .getByRole("button", {
        name:
          choice === "accept"
            ? "Accept seller evidence"
            : "Reopen seller enquiry",
      })
      .click();
    await page
      .getByText(
        choice === "accept" ? "Acceptance submitted." : "Reopening requested.",
        { exact: true },
      )
      .waitFor();
    console.log(
      "Assigned reviewer chose",
      choice,
      "in Chromium for evidence",
      prompt.evidence,
      "at seller revision",
      prompt.revision,
    );
  });
}
