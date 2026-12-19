import test from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
const build = fileURLToPath(
  new URL("../embed/build-workspace.mjs", import.meta.url),
);
const house = fileURLToPath(
  new URL(
    "../../examples/house-buying/portfolio/workspace.json",
    import.meta.url,
  ),
);
test("Follow-up bindings keep the record key fixed and the webchat reusable", () => {
  const tmp = mkdtempSync(join(tmpdir(), "workspace-test-"));
  try {
    const file = join(tmp, "invoice.json"),
      out = join(tmp, "compiled");
    const task = {
      application: "inventory",
      capability: "explain",
      inputOutput: "review",
      messageInput: "query",
      replyOutput: "answer",
      label: "Review invoice",
    };
    const invoice = {
      name: "Invoice review",
      list: {
        application: "inventory",
        capability: "invoices",
        key: "id",
        label: "supplier",
        status: "status",
      },
      detail: {
        application: "inventory",
        capability: "detail",
        input: "id",
        tasks: [task],
      },
    };
    const bundle = (p) => {
      execFileSync(process.execPath, [build, p, out], { stdio: "pipe" });
      return readFileSync(join(out, "app.js"));
    };
    writeFileSync(file, JSON.stringify(invoice));
    assert.ok(bundle(file).equals(bundle(house)));
    for (const invalid of [
      { messageInput: "id" },
      { messageInput: "a.b" },
      { messageInput: undefined },
      { replyOutput: "__proto__" },
      { replyOutput: 4 },
    ]) {
      invoice.detail.tasks = [{ ...task, ...invalid }];
      writeFileSync(file, JSON.stringify(invoice));
      assert.throws(() => bundle(file), /Invalid case task bindings/);
    }
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});
