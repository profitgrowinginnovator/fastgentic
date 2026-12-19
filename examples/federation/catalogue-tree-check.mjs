// Browser fixture for the signed renderer inside an isolated MCP Apps frame.
import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { compileCatalogue } from "./catalogue-bundle.mjs";

const { chromium } = createRequire(
  new URL("../../sdk/package.json", import.meta.url),
)("playwright");
const work = await mkdtemp(join(tmpdir(), "fastgentic-catalogue-"));
let browser;
try {
  const { file, integrity, styleIntegrity } = await compileCatalogue(work);
  const bundle = await readFile(file, "utf8");
  const config = Buffer.from(
    JSON.stringify({
      profile: "fastgentic.signed-presentation@1",
      integrity,
      style_integrity: styleIntegrity,
    }),
  ).toString("hex");
  const loader = await readFile(
    new URL(
      "../../components/infrastructure/local/src/mcp/catalogue.js",
      import.meta.url,
    ),
    "utf8",
  );
  const styles = await readFile(
    new URL("../../sdk/packages/react/presentation.css", import.meta.url),
    "utf8",
  );
  const html = `<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'sha256-${integrity}' 'sha256-3O+DDZ1QpQXuYHD6WSI4PDCH2nuKPizfa5IqaoufwSY='; style-src 'sha256-${styleIntegrity}'"><style>${styles}</style><main data-view="${config}" data-bundle="${bundle}"></main><script>${loader}</script>`;

  browser = await chromium.launch({
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE,
  });
  const page = await browser.newPage();
  await page.setContent(
    '<iframe title="Shared catalogue" sandbox="allow-scripts"></iframe>',
  );
  await page.evaluate((html) => {
    const frame = document.querySelector("iframe");
    window.calls = [];
    window.addEventListener("message", (event) => {
      if (event.source !== frame.contentWindow) return;
      window.calls.push(event.data.method);
      if (event.data.method === "ui/initialize") {
        frame.contentWindow.postMessage(
          {
            jsonrpc: "2.0",
            id: 1,
            result: { protocolVersion: "2026-01-26" },
          },
          "*",
        );
      }
    });
    frame.srcdoc = html;
  }, html);
  await page.waitForFunction(() =>
    window.calls.includes("ui/notifications/initialized"),
  );
  const frame = page.frameLocator("iframe");
  const show = (spec) =>
    page.evaluate((spec) => {
      document.querySelector("iframe").contentWindow.postMessage(
        {
          jsonrpc: "2.0",
          method: "ui/notifications/tool-result",
          params: { structuredContent: { presentation: { spec } } },
        },
        "*",
      );
    }, spec);
  for (const title of ["Invoice reconciliation", "Network switch status"]) {
    await show({
      root: "root",
      elements: {
        root: { type: "Stack", props: {}, children: ["heading", "answer"] },
        heading: { type: "Heading", props: { text: title } },
        answer: { type: "Answer", props: { text: "Review complete." } },
      },
    });
    await frame.getByRole("heading", { name: title }).waitFor();
    await frame.getByText("Review complete.").waitFor();
    assert.equal(
      await frame
        .locator(".fg-presentation")
        .evaluate((node) => getComputedStyle(node).containerType),
      "inline-size",
    );
  }
  await show({ root: "missing", elements: {} });
  await frame
    .getByRole("alert")
    .getByText("Unsupported presentation.")
    .waitFor();
  assert.deepEqual(await page.evaluate(() => window.calls), [
    "ui/initialize",
    "ui/notifications/initialized",
  ]);
  console.log(
    "The same sandboxed MCP Apps bundle rendered both nested fixtures and rejected an invalid tree.",
  );
} finally {
  await browser?.close();
  await rm(work, { recursive: true, force: true });
}
