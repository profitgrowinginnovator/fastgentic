// Protocol fixture for the Rust browser_work integration test. Stdout is
// reserved for requests to the authenticated test principal.
import { chromium } from "playwright";
import { build } from "esbuild";
import assert from "node:assert/strict";
import { createInterface } from "node:readline";
import { mkdir, readFile, writeFile } from "node:fs/promises";
const activation = process.argv.includes("--activation");
const out = process.env.WORK_SHOTS;
await mkdir(out, { recursive: true });
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
const replies = createInterface({ input: process.stdin })[
  Symbol.asyncIterator
]();
const code = (
  await build({
    stdin: {
      contents: `
import {createRoot} from "react-dom/client"
import {FastgenticWorkInbox} from "@fastgentic/react"
import {FastgenticClient} from "@fastgentic/client"
const client=new FastgenticClient({endpoint:"https://fixture.invalid/",getAccessToken:async()=>"fixture",fetch:async(url,opt)=>{
 if(url.pathname!=="/workforce/review")throw Error("unexpected request")
 return Response.json(await window.screenRequest(JSON.parse(opt.body)))
}})
const root=createRoot(document.querySelector("main"));
window.setMode=theme=>{document.body.dataset.theme=theme;root.render(<FastgenticWorkInbox queues={${JSON.stringify(activation ? ["@authorized"] : ["sale", "discount"])}} theme={theme} client={client}/>)}
window.setMode("light")
`,
      loader: "jsx",
      resolveDir: process.cwd(),
    },
    jsx: "automatic",
    bundle: true,
    write: false,
    define: { "process.env.NODE_ENV": '"production"' },
  })
).outputFiles[0].text;
try {
  const p = await browser.newPage();
  p.setDefaultTimeout(7000);
  p.on("pageerror", (error) => console.error(error.message));
  // Interrupt the first read before it reaches the provider. A retry must
  // reload current state without replaying any action.
  let disconnect;
  const firstRead = new Promise((resolve) => {
    disconnect = resolve;
  });
  let offline = true;
  await p.exposeFunction("screenRequest", async (payload) => {
    if (offline) {
      offline = false;
      await firstRead;
      throw Error("offline");
    }
    console.log(JSON.stringify(payload));
    return JSON.parse((await replies.next()).value);
  });
  await p.setContent(
    '<!doctype html><html lang="en"><title>Work inbox</title><body class="fg-presentation"><main style="max-width:1080px;margin:auto;padding:16px"></main></body></html>',
  );
  await p.addStyleTag({
    content: await readFile("packages/react/presentation.css", "utf8"),
  });
  await p.addScriptTag({ path: process.env.AXE_CORE });
  await p.addScriptTag({ content: code });
  const button = (name) => p.getByRole("button", { name, exact: true });
  async function check(stage) {
    await p.mouse.move(0, 0);
    await p.evaluate(() => document.activeElement?.blur());
    for (const width of [1440, 1024, 390, 320]) {
      await p.setViewportSize({
        width,
        height: width === 1440 ? 900 : width === 1024 ? 768 : 844,
      });
      for (const theme of ["light", "dark"]) {
        await p.evaluate((mode) => window.setMode(mode), theme);
        await p.waitForSelector(
          'main .fg-presentation[data-theme="' + theme + '"]',
        );
        await p.evaluate(async () => {
          window.scrollTo(0, 0);
          await document.fonts.ready;
          await new Promise((resolve) =>
            requestAnimationFrame(() => requestAnimationFrame(resolve)),
          );
        });
        const issues = await p.evaluate(async () => ({
          overflow: document.documentElement.scrollWidth > innerWidth,
          violations: (await axe.run()).violations
            .filter((x) => ["serious", "critical"].includes(x.impact))
            .map((x) => x.id),
        }));
        assert.deepEqual(issues, { overflow: false, violations: [] });
        const capture = () =>
          p.screenshot({ fullPage: true, animations: "disabled" });
        // Full-page compositing can repaint the last line after resizing.
        // Require consecutive byte-identical captures before saving evidence.
        let last = await capture(),
          stable = false;
        for (let i = 0; i < 12; i++) {
          const next = await capture();
          if (last.equals(next)) {
            stable = true;
            break;
          }
          last = next;
        }
        assert(stable, `unstable ${stage} ${width} ${theme}`);
        const name = `${stage}-${width}-${theme}.png`;
        if (activation && !process.env.WORK_ACTIVATION_BASELINE) {
          await writeFile(out + "/" + name, last);
          continue;
        }
        const baseline = await readFile(
          activation
            ? process.env.WORK_ACTIVATION_BASELINE + "/" + name
            : new URL(
                "../../docs/evidence/pc15-5/screens/" + name,
                import.meta.url,
              ),
        );
        if (!baseline.equals(last)) {
          // Permit sparse font rasterization differences on the reference host.
          const changed = await p.evaluate(
            async (images) => {
              const rendered = await Promise.all(
                images.map(async (image) => {
                  const img = new Image();
                  img.src = "data:image/png;base64," + image;
                  await img.decode();
                  const ctx = new OffscreenCanvas(
                    img.width,
                    img.height,
                  ).getContext("2d");
                  ctx.drawImage(img, 0, 0);
                  return ctx.getImageData(0, 0, img.width, img.height);
                }),
              );
              const [a, b] = rendered;
              if (a.width !== b.width || a.height !== b.height) return -1;
              let pixels = 0;
              for (let i = 0; i < a.data.length; i += 4) {
                for (let j = i; j < i + 4; j++) {
                  if (a.data[j] !== b.data[j]) {
                    pixels++;
                    break;
                  }
                }
              }
              return pixels;
            },
            [baseline, last].map((b) => b.toString("base64")),
          );
          console.error(name, changed, "different pixels");
          assert(changed >= 0 && changed <= 40, "visual regression in " + name);
        }
        await writeFile(out + "/" + name, last);
      }
    }
    console.error(stage + " passed");
  }
  await p
    .getByRole("status")
    .filter({ hasText: "Loading work inbox…" })
    .waitFor();
  disconnect();
  await p.getByRole("alert").waitFor();
  await button("Reload inbox").focus();
  await p.keyboard.press("Enter");
  if (activation) {
    await button("Start automation").waitFor();
    await check("ready");
    await button("Start automation").click();
    await button("Pause automation").waitFor();
    await check("active");
    await button("Pause automation").click();
    await button("Resume automation").waitFor();
    await check("paused");
    await button("Resume automation").click();
    await button("Pause automation").waitFor();
  } else {
    await button("Open & claim").waitFor();
    await button("Work history").click();
    await p.getByText("No items to show.", { exact: true }).waitFor();
    await check("empty");
    await button("Back to inbox").click();
    await button("Open & claim").waitFor();
    await check("inbox");
    await button("Open & claim").click();
    await p.getByText("Sale contract · v4", { exact: true }).click();
    await check("contract");
    await button("Approve").click();
    await p.getByText("1 of 2", { exact: true }).waitFor();
    await button("Back to inbox").click();
    await button("Review request").click();
    await p.getByText("Renewal quote · v2", { exact: true }).click();
    await p.getByText("Reject…", { exact: true }).click();
    await p.getByRole("textbox").fill("Revise terms");
    await check("discount");
    await button("Reject").click();
    await p.getByText("Reject", { exact: true }).waitFor();
    await button("Back to inbox").click();
    await button("Work history").click();
    await button("View decision").waitFor();
    await check("history");
  }
} finally {
  await browser.close();
  process.stdin.destroy();
}
