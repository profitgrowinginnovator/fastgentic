import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { readFileSync, mkdirSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { withGateway } from "./browser-session.mjs";
export async function checkSellerEnquiry(work, url, browser, mode, contexts) {
  const shots = join(work, "screenshots");
  mkdirSync(shots, { recursive: true });
  const errors = [];
  async function signIn(role) {
    const ctx = contexts?.get(role) ?? (await browser.newContext());
    const page = await ctx.newPage();
    page.setDefaultTimeout(150000);
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(url);
    await page
      .getByLabel("Role credential")
      .fill(readFileSync(join(work, "credentials", role), "utf8"));
    await page.getByRole("button", { name: "Open workspace" }).click();
    await page.getByRole("heading", { name: "Extension enquiry" }).waitFor();
    return page;
  }
  const [seller, lawyer, buyer] = await Promise.all(
    (mode === "--authorise-only"
      ? ["seller", "seller_firm"]
      : ["seller", "seller_firm", "buyer_firm"]
    ).map(signIn),
  );
  const button = (page, name) =>
    page.getByRole("button", { name, exact: true });
  const refresh = (page) => button(page, "Refresh enquiry").click();
  if (mode === "--covenant") {
    for (const page of [seller, lawyer, buyer]) {
      await page
        .getByLabel("Evidence subject")
        .selectOption("covenant-consent");
      await page
        .getByRole("heading", { name: "Covenant consent enquiry" })
        .waitFor();
    }
    const file = (name) =>
      fileURLToPath(
        new URL("../knowledge/documents/" + name + ".md", import.meta.url),
      );
    const saved = new DatabaseSync(
      join(work, "sellerfirm/sql/business.sqlite"),
      { readOnly: true },
    );
    let phase;
    try {
      phase = saved
        .prepare("SELECT status FROM question WHERE case_id=? AND subject=?")
        .get("FG-CONV-001", "covenant-consent")?.status;
      assert.ok(["open", "answered", "authorised", "closed"].includes(phase));
      if (phase !== "open") {
        assert.equal(
          saved
            .prepare(
              "SELECT evidence FROM question WHERE case_id=? AND subject=?",
            )
            .get("FG-CONV-001", "covenant-consent").evidence,
          "86b1eb802fc559094570f2411d6c0be60a8c8f23af95f67b038e97c97516fa27",
        );
      }
    } finally {
      saved.close();
    }
    await refresh(seller);
    if (phase === "open") {
      await seller.getByText("open", { exact: true }).waitFor();
      const upload = seller.getByLabel("Covenant consent document");
      await upload.setInputFiles(file("certificate"));
      await seller
        .getByLabel("Review note")
        .fill("Please check the consent for this extension.");
      await button(seller, "Submit evidence").click();
      await seller.getByRole("alert").waitFor();
      await refresh(seller);
      await seller.getByText("open", { exact: true }).waitFor();
      await upload.setInputFiles(file("covenant-consent"));
      await seller
        .getByLabel("Review note")
        .fill("Submitted the consent requested by the buyer firm.");
      await button(seller, "Submit evidence").click();
      await seller.getByText("answered", { exact: true }).waitFor();
    }
    if (phase === "open" || phase === "answered") {
      await refresh(lawyer);
      await button(lawyer, "Read version 1").click();
      assert.equal(
        await lawyer.locator("pre").textContent(),
        readFileSync(file("covenant-consent"), "utf8"),
      );
      await lawyer
        .getByLabel("Review note")
        .fill("Consent verified against the signed title enquiry.");
      await button(lawyer, "Authorise response").click();
      await lawyer.getByText("authorised", { exact: true }).waitFor();
    }
    await refresh(buyer);
    if (phase !== "closed") {
      await buyer.getByLabel("Review note").fill("Verified consent received.");
      await button(buyer, "Accept evidence").click();
    }
    await buyer.getByText("closed", { exact: true }).waitFor();
    await buyer.screenshot({
      path: join(shots, "buyer-accepted-covenant.png"),
    });
    const db = new DatabaseSync(join(work, "sellerfirm/sql/business.sqlite"), {
      readOnly: true,
    });
    try {
      assert.deepEqual(
        db
          .prepare(
            "SELECT subject,status FROM question WHERE case_id=? ORDER BY subject",
          )
          .all("FG-CONV-001")
          .map((row) => [row.subject, row.status]),
        [
          ["covenant-consent", "closed"],
          ["extension-certificate", "open"],
        ],
      );
    } finally {
      db.close();
    }
    assert.deepEqual(errors, []);
    console.log(
      "Three authenticated roles closed the covenant enquiry, rejected an unrelated attachment and preserved the open extension enquiry.",
    );
    return;
  }
  if (mode === "--closed-history") {
    await refresh(lawyer);
    await lawyer.getByText("closed", { exact: true }).waitFor();
    await refresh(buyer);
    await buyer.getByText("closed", { exact: true }).waitFor();
  } else {
    if (buyer) {
      await refresh(buyer);
      await buyer.getByRole("alert").waitFor();
      assert.equal(await buyer.locator("main code").count(), 0);
    }
    await refresh(seller);
    await seller.getByText("open", { exact: true }).waitFor();
    await seller
      .getByLabel("Building completion certificate")
      .setInputFiles(
        fileURLToPath(
          new URL("../knowledge/documents/certificate.md", import.meta.url),
        ),
      );
    await seller
      .getByLabel("Review note")
      .fill("Certificate attached for legal review.");
    await button(seller, "Submit evidence").click();
    await seller.getByText("answered", { exact: true }).waitFor();
    await refresh(lawyer);
    await button(lawyer, "Read version 1").click();
    assert.match(await lawyer.locator("pre").innerText(), /certificate/i);
    await lawyer
      .getByLabel("Review note")
      .fill("Reviewed the completion certificate.");
    await button(lawyer, "Authorise response").click();
    await lawyer.getByText("authorised", { exact: true }).waitFor();
    await lawyer.screenshot({ path: join(shots, "seller-firm-enquiry.png") });
    if (mode === "--authorise-only") {
      const db = new DatabaseSync(
        join(work, "sellerfirm/sql/business.sqlite"),
        { readOnly: true },
      );
      try {
        const row = db
          .prepare(
            "SELECT status,revision,evidence FROM question WHERE case_id=? AND subject=?",
          )
          .get("FG-CONV-001", "extension-certificate");
        assert.equal(row.status, "authorised");
        assert.equal(row.revision, 3);
        assert.match(row.evidence, /^[a-f0-9]{64}$/);
        assert.deepEqual(errors, []);
        console.log(
          "Authenticated seller uploaded the certificate and seller conveyancer reviewed and authorised revision",
          row.revision,
          "with evidence digest",
          row.evidence,
        );
      } finally {
        db.close();
      }
      return;
    }

    await refresh(buyer);
    await buyer.getByText("authorised", { exact: true }).waitFor();
    await buyer
      .getByLabel("Review note")
      .fill("Please confirm the certificate covers the extension.");
    await button(buyer, "Reopen enquiry").click();
    await buyer.getByText(/Enquiry reopened for the seller firm/).waitFor();
    await refresh(seller);
    await seller.getByText("open", { exact: true }).waitFor();
    await seller
      .getByText(
        /Latest review note · Please confirm the certificate covers the extension/,
      )
      .waitFor();
    await seller
      .getByLabel("Review note")
      .fill("Confirmed the recorded certificate covers the extension.");
    await button(seller, "Submit evidence").click();
    await seller.getByText("answered", { exact: true }).waitFor();
    await refresh(lawyer);
    await button(lawyer, "Read version 1").click();
    await lawyer
      .getByLabel("Review note")
      .fill("Confirmed the scope with the seller.");
    await button(lawyer, "Authorise response").click();
    await lawyer.getByText("authorised", { exact: true }).waitFor();
    await refresh(buyer);
    await buyer.getByText("authorised", { exact: true }).waitFor();
    await buyer.getByLabel("Review note").fill("Evidence accepted.");
    await button(buyer, "Accept evidence").click();
    await buyer.getByText("closed", { exact: true }).waitFor();
    console.log(
      "Buyer firm closed the authorised enquiry",
      await buyer.locator("main code").innerText(),
    );
    await buyer.screenshot({ path: join(shots, "buyer-firm-accepted.png") });
  }
  await button(lawyer, "Read enquiry history").click();
  const timeline = lawyer.getByRole("region", {
    name: "Last 16 enquiry changes",
  });
  await timeline.waitFor();
  assert.deepEqual(await timeline.locator("li strong").allTextContents(), [
    "Revision 2 · answered",
    "Revision 3 · authorised",
    "Revision 4 · open",
    "Revision 5 · answered",
    "Revision 6 · authorised",
    "Revision 7 · closed",
  ]);
  await lawyer.screenshot({ path: join(shots, "private-enquiry-history.png") });
  assert.equal(await button(buyer, "Read enquiry history").count(), 0);
  const post = (path, key, body) =>
    fetch(url + path, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: "Bearer " + key,
      },
      body: JSON.stringify(body),
      signal: AbortSignal.timeout(90000),
    });
  const seed = readFileSync(join(work, "credentials/buyer_firm"), "utf8");
  const session = await post("/local-access-token", seed, {});
  assert.equal(
    (
      await post(
        "/invoke/sellerfirm.enquiry_history",
        (await session.json()).access_token,
        { case_id: "FG-CONV-001", subject: "extension-certificate" },
      )
    ).status,
    403,
  );
  console.log(
    "Seller firm retrieved six signed enquiry revisions. Direct foreign history request denied.",
  );
  assert.deepEqual(errors, []);
  const db = new DatabaseSync(join(work, "sellerfirm/sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    assert.equal(
      db
        .prepare(
          "SELECT COUNT(*) n FROM artifact WHERE case_id=? AND document=?",
        )
        .get("FG-CONV-001", "extension-certificate").n,
      1,
    );
    assert.deepEqual(
      db
        .prepare(
          "SELECT status FROM enquiry_history WHERE case_id='FG-CONV-001' AND subject='extension-certificate' ORDER BY revision",
        )
        .all()
        .map((row) => row.status),
      ["answered", "authorised", "open", "answered", "authorised", "closed"],
    );
    assert.equal(
      db
        .prepare("SELECT status FROM question WHERE case_id=? AND subject=?")
        .get("FG-CONV-001", "extension-certificate").status,
      "closed",
    );
  } finally {
    db.close();
  }
}
if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  if (!process.argv[2])
    throw Error("Supply the prepared private seller workspace");
  const work = resolve(process.argv[2]);
  await withGateway(work, "sellerfirm", (url, browser) =>
    checkSellerEnquiry(work, url, browser, process.argv[3]),
  );
}
