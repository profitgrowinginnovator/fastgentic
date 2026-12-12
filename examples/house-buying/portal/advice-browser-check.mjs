import assert from "node:assert/strict";
import { mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { startAdviceModels } from "../knowledge/model.mjs";
import { services } from "../../services.mjs";
import { withGateway } from "./browser-session.mjs";
if (!process.argv[2])
  throw Error("Supply the prepared buyer-firm advice workspace");
const dir = resolve(process.argv[2]),
  procs = services(),
  shots = join(dir, "screenshots");
mkdirSync(shots, { recursive: true });
try {
  const prepared = Boolean(process.argv[3])||Boolean(process.env.FASTGENTIC_DEMO_PORTS);
  const model = await startAdviceModels(prepared ? {launch(){throw Error("Prepared advice must reuse its Rust-owned model service");}} : procs,process.argv[3]);
  console.log(JSON.stringify({event:"advice-model-ready",...model}));
  await withGateway(dir, "buyer-firm", async (url, browser) => {
    const app = "buyerfirmadvice",
      base = new URL("../knowledge/documents/", import.meta.url);
    const manifest = JSON.parse(readFileSync(new URL("index.json", base)));
    const js = await (await fetch(url + "/app.js")).text();
    const gift = readFileSync(new URL("gift.md", base), "utf8");
    assert.ok(!js.includes(gift.split("\n").filter(Boolean).at(-1)));
    const receipt = [];
    for (const [role, question] of [
      ["buyer", "What does the mortgage offer mean for me?"],
      ["buyer_firm", "Review the gifted deposit evidence."],
    ]) {
      const credential = readFileSync(join(dir, "credentials", role), "utf8");
      const page = await (await browser.newContext()).newPage();
      page.setDefaultTimeout(180000);
      await page.goto(url);
      await page.getByLabel("Role credential").fill(credential);
      await page.getByRole("button", { name: "Open workspace" }).click();
      await page.getByRole("heading", { name: "Case advice" }).waitFor();
      if (role === "buyer_firm")
        await page.getByLabel("Review topic").selectOption(app + ".aml");
      else {
        const post = (path, key, data) =>
          fetch(url + path, {
            method: "POST",
            headers: {
              "Content-Type": "application/json",
              Authorization: "Bearer " + key,
            },
            body: JSON.stringify(data),
            signal: AbortSignal.timeout(90000),
          }).catch((cause) => {
            throw Error("Advice gateway request failed at " + path, { cause });
          });
        const t = await post("/local-access-token", credential, {});
        assert.equal(t.status, 200);
        const token = (await t.json()).access_token;
        const denied = await post("/invoke/" + app + ".customer", token, {
          case_id: "FG-CONV-001",
          citation: { id: "gift", version: 1 },
        });
        const body = await denied.text();
        assert.ok(!body.includes(gift.split("\n").filter(Boolean).at(-1)));
        assert.ok(
          denied.status === 422 ||
            (denied.status === 200 && JSON.parse(body).status === "failed"),
        );
      }
      await page.getByLabel("Question about the case").fill(question);
      const started=Date.now();
      const pending=page.waitForResponse(response=>new URL(response.url()).pathname==="/invoke/"+app+"."+(role==="buyer_firm"?"aml":"customer") && response.request().method()==="POST",{timeout:180000});
      await page.getByRole("button", { name: "Ask case assistant" }).click();
      const response=await pending, execution=await response.json();
      console.log(JSON.stringify({event:"case-advice-returned",role,http_status:response.status(),duration_ms:Date.now()-started,status:execution.status??null,failure:typeof execution.failure==="string"&&/^[a-z-]{1,40}$/.test(execution.failure)?execution.failure:null}));
      assert.equal(response.status(),200,"The one advice request was rejected; do not retry an uncertain model effect");
      assert.equal(execution.status,"completed","The advice request did not complete");
      await page.getByRole("heading", { name: "Draft response" }).waitFor();
      const log = page.getByRole("log", { name: "Case conversation" });
      assert.ok((await log.textContent()).includes(question));
      assert.match(
        await page
          .getByRole("region", { name: "Advice execution" })
          .innerText(),
        /^completed · revision [0-9]+/,
      );
      const citation = page
        .getByRole("button", { name: / · version 1$/ })
        .first();
      const id = (await citation.innerText()).split(" ·")[0];
      const doc = manifest.find((v) => v.id === id);
      assert.ok(doc?.acl.includes(role === "buyer" ? "buyer" : "buyer-firm"));
      await citation.click();
      const opened = page.getByRole("region", { name: "Retrieved source" });
      assert.equal(
        await opened.locator("pre").innerText(),
        readFileSync(new URL(doc.path, base), "utf8"),
      );
      receipt.push([
        role,
        await page.locator("article code").innerText(),
        id,
        doc.sha256,
      ]);
      await page.screenshot({ path: join(shots, role + "-cited-advice.png") });
    }
    const db = new DatabaseSync(
      join(dir, "buyer-firm/state/executions.sqlite"),
      { readOnly: true },
    );
    try {
      for (const [role, id, doc, digest] of receipt) {
        const record = JSON.parse(
          db.prepare("select record from executions where id=?").get(id).record,
        );
        assert.equal(record.status, "completed");
        const out = JSON.parse(record.output_json);
        assert.ok(
          out.tokens.output > 0 &&
            out.citations.some((c) => c.id === doc && c.version === 1),
        );
        console.log(
          role,
          id,
          doc,
          digest,
          "generated tokens",
          out.tokens.output,
        );
      }
    } finally {
      db.close();
    }
  });
} finally {
  await procs.close();
}
