// Exercise the reusable paired comparison against unrelated synthetic text.
import { build } from "esbuild";
import { chromium } from "playwright";
import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
const [file] = (
  await build({
    stdin: {
      contents:
        'export {readTrackedChanges} from "./dist/documents.js"; export {zipSync,strToU8} from "fflate";',
      resolveDir: fileURLToPath(new URL("../packages/react/", import.meta.url)),
    },
    bundle: true,
    write: false,
    format: "iife",
    globalName: "reader",
  })
).outputFiles;
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
});
try {
  const page = await browser.newPage();
  await page.route("https://comparison.invalid/", (route) =>
    route.fulfill({ contentType: "text/html", body: "<!doctype html>" }),
  );
  await page.goto("https://comparison.invalid/");
  await page.addScriptTag({ content: file.text });
  const result = await page.evaluate(async () => {
    const { zipSync, strToU8, readTrackedChanges } = window.reader;
    async function make(text) {
      const xml =
        '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p>' +
        text +
        "</w:p></w:body></w:document>";
      const bytes = zipSync(
        { "word/document.xml": strToU8(xml), padding: new Uint8Array(12000) },
        { level: 0 },
      );
      const digest = Array.from(
        new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)),
        (b) => b.toString(16).padStart(2, "0"),
      ).join("");
      return { bytes, digest };
    }
    const before = await make("<w:r><w:t>Delivery Friday</w:t></w:r>"),
      after = await make(
        "<w:r><w:t>Delivery </w:t></w:r><w:del><w:r><w:delText>Friday</w:delText></w:r></w:del><w:ins><w:r><w:t>Monday</w:t></w:r></w:ins>",
      );
    const wrong = await make("<w:r><w:t>Refund Friday</w:t></w:r>");
    return Promise.all(
      [before, wrong, { ...before, digest: wrong.digest }, undefined].map((b) =>
        readTrackedChanges(after.bytes, after.digest, b).catch(
          (e) => e.message,
        ),
      ),
    );
  });
  assert.deepEqual(result, [
    [
      { kind: "deleted", text: "Friday" },
      { kind: "inserted", text: "Monday" },
    ],
    "Tracked text does not match original",
    "Document digest mismatch",
    "Invalid document reference",
  ]);
} finally {
  await browser.close();
}
