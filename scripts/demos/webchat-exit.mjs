// Standalone test processes only, after every assertion and browser.close().
// Chrome helpers on macOS can inherit the stderr pipe after Chrome exits.
// Allow normal shutdown first and never mask a live browser, timer or socket.
export function finishBrowserCheck() {
  if (process.platform !== "darwin") return;
  // A pending cleanup timer may still be active at the first check.
  setInterval(() => {
    const resources = process.getActiveResourcesInfo();
    if (
      resources.includes("PipeWrap") &&
      resources.every((kind) => ["PipeWrap", "TTYWrap"].includes(kind))
    ) {
      process.exit(process.exitCode ?? 0);
    }
  }, 1000).unref();
}
