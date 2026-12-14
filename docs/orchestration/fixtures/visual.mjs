// RD-0 browser fixture. Run from the repository root after npm ci --prefix sdk.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { resolve } from "node:path";

const require = createRequire(
  new URL("../../../sdk/package.json", import.meta.url),
);
const { build } = require("esbuild");
const { chromium } = require("playwright");
const output = resolve(process.argv[2] ?? "target/rd0-visual");
await mkdir(output, { recursive: true });

const { outputFiles } = await build({
  stdin: {
    resolveDir: resolve("sdk"),
    loader: "jsx",
    contents: `
      import React from "react";
      import { createRoot } from "react-dom/client";
      import { FastgenticProcessTimeline } from "./packages/react/src/timeline.tsx";
      const definition = {
        component: "ProcessTimeline@1",
        title: "Approval progress",
        field: "stage",
        milestones: [
          { id: "received", label: "Request received" },
          { id: "review", label: "Independent review" },
          { id: "decision", label: "Decision recorded" },
        ],
        exceptions: [],
      };
      createRoot(document.querySelector("#timeline")).render(
        <FastgenticProcessTimeline spec={definition} record={{stage: "review"}} />,
      );`,
  },
  bundle: true,
  write: false,
  format: "iife",
  jsx: "automatic",
  define: { "process.env.NODE_ENV": '"production"' },
});

const styles = `
  :root { color-scheme: light; --page: #eef3f8; --card: #ffffff;
    --text: #15223a; --muted: #49617a; --line: #d5dfe9; --accent: #14549e;
    --current: #e8f2ff; }
  :root[data-theme=dark] { color-scheme: dark; --page: #101722;
    --card: #182332; --text: #f1f5fb; --muted: #b5c5d7;
    --line: #39506a; --accent: #9eccff; --current: #233c56; }
  * { box-sizing: border-box; }
  body { margin: 0; padding: clamp(16px, 5vw, 64px); background: var(--page);
    color: var(--text); font: 16px/1.5 system-ui, sans-serif; }
  main { margin: 0 auto; max-width: 42rem; }
  h1 { margin: 0 0 8px; font-size: clamp(30px, 5vw, 48px); line-height: 1.12;
    letter-spacing: -.04em; }
  main > p { margin: 0 0 24px; color: var(--muted); }
  section { background: var(--card); border: 1px solid var(--line);
    border-radius: 16px; padding: clamp(16px, 4vw, 32px); }
  h2 { font-size: 20px; margin: 0 0 16px; }
  ol { margin: 0; padding-left: 24px; }
  li { padding: 9px 10px; border-radius: 8px; overflow-wrap: anywhere; }
  li::marker { color: var(--muted); }
  li[aria-current=step] { background: var(--current); }
  small { display: block; color: var(--muted); font-size: 14px; }
  li[aria-current=step] small { color: var(--accent); font-weight: 650; }
  :root[data-defect=true] section { width: 540px; }
  :root[data-defect=true] small { color: #b8c2cd; }
`;

const matrix = [
  {
    name: "seeded-defect-mobile",
    width: 390,
    height: 844,
    theme: "light",
    defect: true,
  },
  {
    name: "desktop-light",
    width: 1440,
    height: 900,
    theme: "light",
    defect: false,
  },
  {
    name: "compact-dark",
    width: 1024,
    height: 768,
    theme: "dark",
    defect: false,
  },
  {
    name: "mobile-light",
    width: 390,
    height: 844,
    theme: "light",
    defect: false,
  },
  {
    name: "mobile-dark",
    width: 390,
    height: 844,
    theme: "dark",
    defect: false,
  },
  {
    name: "reflow-light",
    width: 320,
    height: 700,
    theme: "light",
    defect: false,
  },
];

const browser = await chromium.launch({ channel: "chrome" });
const reports = [];
try {
  for (const scenario of matrix) {
    const page = await browser.newPage({
      viewport: { width: scenario.width, height: scenario.height },
      colorScheme: scenario.theme,
      reducedMotion: "reduce",
    });
    try {
      await page.setContent(`<!doctype html>
        <html lang="en" data-theme="${scenario.theme}" data-defect="${scenario.defect}">
          <meta charset="utf-8"><title>Approval workflow</title>
          <style>${styles}</style>
          <main><h1>Approval workflow</h1>
            <p>Track a request through independent review.</p>
            <div id="timeline"></div>
          </main>
        </html>`);
      await page.addScriptTag({ content: outputFiles[0].text });
      const region = page.getByRole("region", { name: "Approval progress" });
      await region.waitFor();
      assert.equal(await region.getByRole("listitem").count(), 3);
      assert.equal(await region.locator('[aria-current="step"]').count(), 1);
      assert.match(
        await region.locator('[aria-current="step"]').innerText(),
        /Independent review/,
      );
      const layout = await page.evaluate(() => {
        const luminance = (colour) => {
          const channels = colour
            .match(/\d+/g)
            .slice(0, 3)
            .map((value) => Number(value) / 255)
            .map((value) =>
              value <= 0.04045
                ? value / 12.92
                : ((value + 0.055) / 1.055) ** 2.4,
            );
          return (
            channels[0] * 0.2126 + channels[1] * 0.7152 + channels[2] * 0.0722
          );
        };
        const panel = document.querySelector("section");
        const ratios = [...panel.querySelectorAll("li span, li small, h2")].map(
          (text) => {
            const current = text.closest('[aria-current="step"]');
            const background = getComputedStyle(
              current ?? panel,
            ).backgroundColor;
            const values = [
              luminance(getComputedStyle(text).color),
              luminance(background),
            ];
            return (Math.max(...values) + 0.05) / (Math.min(...values) + 0.05);
          },
        );
        return {
          overflowPx: document.documentElement.scrollWidth - innerWidth,
          minContrast: Math.min(...ratios),
        };
      });
      if (scenario.defect) {
        assert.ok(
          layout.overflowPx > 0,
          "Seeded fixed width should fail reflow",
        );
        assert.ok(
          layout.minContrast < 4.5,
          "Seeded status colour should fail contrast",
        );
      } else {
        assert.equal(
          layout.overflowPx,
          0,
          "Corrected fixture should fit the viewport",
        );
        assert.ok(
          layout.minContrast >= 4.5,
          "Timeline text should meet 4.5:1 contrast",
        );
      }
      const screenshot = `${scenario.name}.png`;
      await page.screenshot({
        path: resolve(output, screenshot),
        fullPage: false,
      });
      reports.push({ ...scenario, ...layout, screenshot });
    } finally {
      await page.close();
    }
  }
  const inputs = {};
  for (const path of [
    "docs/orchestration/fixtures/visual.mjs",
    "sdk/packages/react/src/timeline.tsx",
    "sdk/package-lock.json",
  ]) {
    inputs[path] = createHash("sha256")
      .update(await readFile(path))
      .digest("hex");
  }
  const report = {
    recordedAt: new Date().toISOString(),
    browser: browser.version(),
    node: process.version,
    inputSha256: inputs,
    reports,
  };
  await writeFile(
    resolve(output, "results.json"),
    JSON.stringify(report, null, 2) + "\n",
  );
  process.stdout.write(JSON.stringify(report) + "\n");
} finally {
  await browser.close();
}
