// Local presenter adapter. Pauses before the next authenticated operation, never inside a guest store.
import { readFileSync } from "node:fs";
import { write } from "../travel/runtime.mjs";
import { setTimeout as delay } from "node:timers/promises";
const attached = new WeakSet();
export async function attachAutoplay(browser) {
  const file = process.env.FASTGENTIC_AUTOPLAY_CONTROL;
  if (!file || attached.has(browser)) return;
  attached.add(browser);
  const load = () => {
    const bytes = readFileSync(file);
    if (bytes.length > 4096) throw Error("Autoplay control budget exceeded");
    const value = JSON.parse(bytes);
    if (
      value.schema_version !== 1 ||
      value.source !== "synthetic-participants" ||
      typeof value.paused !== "boolean" ||
      (value.pause_before !== undefined &&
        (!Array.isArray(value.pause_before) ||
          value.pause_before.length > 8 ||
          value.pause_before.some(
            (path) =>
              !["/workforce/review", "/resume", "/deliver"].includes(path),
          ))) ||
      !Number.isSafeInteger(value.deadline) ||
      Date.now() > value.deadline
    )
      throw Error("Autoplay control expired");
    return value;
  };
  const original = browser.newContext.bind(browser);
  browser.newContext = async (...args) => {
    const context = await original(...args);
    let closed = false;
    context.on("close", () => {
      closed = true;
    });
    await context.exposeBinding(
      "fastgenticDemoControl",
      ({ page, frame }, command) => {
        if (
          frame !== page.mainFrame() ||
          new URL(page.url()).hostname !== "127.0.0.1" ||
          !["pause", "resume", "takeover", "status"].includes(command)
        )
          throw Error("Invalid presenter control");
        const value = load();
        if (command !== "status") {
          value.paused = command !== "resume";
          write(file, value);
        }
        return {
          paused: value.paused,
          message:
            command === "takeover"
              ? "Autoplay paused. Open this workspace in your own browser with the role credential to make different choices."
              : "Synthetic participant autoplay " +
                (value.paused ? "paused" : "resumed"),
        };
      },
    );
    await context.route("**/*", async (route) => {
      const request = route.request(),
        url = new URL(request.url());
      if (
        request.method() === "POST" &&
        url.hostname === "127.0.0.1" &&
        /^\/(invoke\/|resume$|deliver$|cancel$|workforce\/)/.test(url.pathname)
      ) {
        try {
          const value = load();
          if (value.pause_before?.includes(url.pathname)) {
            value.pause_before = value.pause_before.filter(
              (path) => path !== url.pathname,
            );
            value.paused = true;
            write(file, value);
          }
          while (!closed && load().paused) await delay(100);
          if (closed) return;
        } catch {
          if (closed) return;
          await route.abort();
          return;
        }
      }
      await route.continue();
    });
    return context;
  };
}
