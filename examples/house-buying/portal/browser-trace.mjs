// Chromium trace-event format. Never retain HTTP headers, bodies, full URLs or DOM snapshots.
export function recordGatewayTrace(origin) {
  const events = [];
  let lane = 0;
  return {
    attach(page) {
      const tid = ++lane,
        starts = new WeakMap();
      page.on("request", (req) => {
        const url = new URL(req.url());
        if (
          url.origin !== origin ||
          req.method() !== "POST" ||
          !/^(?:\/(?:local-access-token|whoami|logout|discover|resume)|\/invoke\/[a-z][a-z0-9_.]*)$/.test(
            url.pathname,
          )
        )
          return;
        starts.set(req, {
          name: url.pathname,
          ts: Math.floor(performance.now() * 1000),
        });
      });
      page.on("response", (r) => {
        const item = starts.get(r.request());
        if (!item || events.length >= 256) return;
        events.push({
          ...item,
          cat: "fastgentic.sdk",
          ph: "X",
          pid: 1,
          tid,
          dur: Math.max(1, Math.floor(performance.now() * 1000) - item.ts),
          args: { status: r.status() },
        });
      });
    },
    snapshot() {
      return { displayTimeUnit: "ms", traceEvents: events };
    },
  };
}
