// Test-only client. Connect directly to a local SDK server with a fresh
// synthetic signed-timer profile. No browser persistence or mocked replies.
import { chromium } from "playwright";
import { build } from "esbuild";
import { readFile, mkdir } from "node:fs/promises";
import assert from "node:assert/strict";
const [endpoint, file, out, axe] = process.argv.slice(2);
assert.match(endpoint, /^http:\/\/127\.0\.0\.1:\d+$/);
const token = await readFile(file, "utf8");
const js = (
  await build({
    stdin: {
      contents: `
import {createRoot} from "react-dom/client"
import {FastgenticSchedules} from "@fastgentic/react"
import {FastgenticClient} from "@fastgentic/client"
const client=new FastgenticClient({endpoint:location.origin+"/",allowLocalHttp:true,getAccessToken:()=>window.credential()})
const root=createRoot(document.querySelector("main"))
window.mode=theme=>root.render(<FastgenticSchedules client={client} theme={theme}/>)
window.mode("light")
`,
      resolveDir: process.cwd(),
      loader: "jsx",
    },
    jsx: "automatic",
    bundle: true,
    write: false,
    define: { "process.env.NODE_ENV": '"production"' },
  })
).outputFiles[0].text;
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
try {
  await mkdir(out, { recursive: true });
  const p = await browser.newPage();
  p.setDefaultTimeout(10000);
  await p.route(endpoint + "/", (r) =>
    r.fulfill({
      contentType: "text/html",
      body: '<!doctype html><html lang="en"><meta charset="utf-8"><title>Schedules</title><body style="margin:0"><main></main></body></html>',
    }),
  );
  await p.goto(endpoint + "/");
  await p.exposeFunction("credential", () => token);
  await p.addStyleTag({ path: "packages/react/webchat.css" });
  await p.addScriptTag({ path: axe });
  await p.addScriptTag({ content: js });
  const btn = (name) => p.getByRole("button", { name });
  const row = btn(/Import invoices/);
  await row.waitFor();
  await p
    .getByRole("img", { name: /4 runs, 2 completed, 1 failed, 1 waiting/ })
    .waitFor();
  for (const width of [1440, 1024, 390, 320]) {
    await p.setViewportSize({
      width,
      height: width === 1440 ? 900 : width === 1024 ? 768 : 844,
    });
    for (const theme of ["light", "dark"]) {
      await p.evaluate((t) => window.mode(t), theme);
      await p.locator('.fg-schedules[data-theme="' + theme + '"]').waitFor();
      async function capture(state) {
        const failures = await p.evaluate(async () => {
          const result = await axe.run();
          return result.violations
            .filter((v) => ["serious", "critical"].includes(v.impact))
            .map((v) => [v.id, v.nodes[0].target]);
        });
        await p.screenshot({
          path: out + "/" + state + "-" + width + "-" + theme + ".png",
          fullPage: state === "workspace",
        });
        assert.deepEqual(failures, []);
        assert.equal(await p.evaluate(() => document.body.scrollWidth), width);
      }
      await capture("workspace");
      await btn(/Check stock availability/).click();
      await p.getByText(/worker declined/).waitFor();
      await capture("failure");
      await p.keyboard.press("Escape");
    }
  }
  await row.focus();
  await p.keyboard.press("Enter");
  await btn("Pause schedule").click();
  await p.getByText("paused", { exact: true }).waitFor();
  await row.click();
  await btn("Resume schedule").click();
  await p.getByRole("dialog").waitFor({ state: "hidden" });
  await row.click();
  const send = async (body) => {
    const res = await p.request.post(endpoint + "/schedules", {
      headers: { Authorization: "Bearer " + token },
      data: body,
    });
    assert.equal(res.status(), 200);
    return res.json();
  };
  const { items } = await send({ op: "list" });
  const { id, generation, revision } = items.find(
    (x) => x.label === "Import invoices",
  ).view.status;
  await send({ op: "control", id, generation, revision, control: "pause" });
  await btn("Pause schedule").click();
  await p
    .getByRole("alert")
    .getByText(/schedule changed/)
    .or(p.getByText(/schedule changed/))
    .first()
    .waitFor();
  await btn("Refresh").click();
  await row.click();
  await btn("Resume schedule").click();
  await btn("History").click();
  await p
    .getByText(/· resume/)
    .first()
    .waitFor();
  console.log(
    "16 accessible schedule views, keyboard control, stale action and history passed",
  );
} finally {
  await browser.close();
}
