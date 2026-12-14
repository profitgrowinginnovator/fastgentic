import { readFileSync } from "node:fs";
import { createServer } from "node:https";
import { pathToFileURL } from "node:url";

const repository = "profitgrowinginnovator/fastgentic";
const issuesPath = "/repos/" + repository + "/issues";
const upstream = new URL(issuesPath, "https://api.github.com");
upstream.search = "state=all&labels=fastgentic-redesign&per_page=100";
const refreshMs = 120_000;
const maxBytes = 1024 * 1024;
const issueUrl = new RegExp("^https://github\\.com/" + repository + "/issues/([1-9]\\d*)$");

export function registeredIssues(backlog) {
  if (backlog.repository !== repository || backlog.tasks.length !== 17) {
    throw new Error("Expected the 17 registered Fastgentic redesign tasks");
  }
  const numbers = new Set();
  for (const task of backlog.tasks) {
    const id = Number(issueUrl.exec(task.github_issue)?.[1]);
    if (!Number.isSafeInteger(id) || numbers.has(id)) throw new Error("Ambiguous issue mapping");
    numbers.add(id);
  }
  return numbers;
}

async function publicIssues() {
  const response = await fetch(upstream, {
    redirect: "error",
    signal: AbortSignal.timeout(8000),
    headers: { Accept: "application/vnd.github+json", "User-Agent": "fastgentic-symphony-tracker" },
  });
  if (!response.ok || !response.body || response.headers.get("link")?.includes('rel="next"')) {
    await response.body?.cancel();
    throw new Error("Public issue snapshot unavailable");
  }
  const reader = response.body.getReader();
  const chunks = [];
  let length = 0;
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      length += value.length;
      if (length > maxBytes) throw new Error("Public issue snapshot too large");
      chunks.push(value);
    }
    return JSON.parse(Buffer.concat(chunks, length).toString("utf8"));
  } finally {
    await reader.cancel();
  }
}

function issueSnapshot(rows, numbers) {
  if (!Array.isArray(rows)) throw new Error("Unexpected issue snapshot");
  const issues = new Map();
  for (const row of rows) {
    if (!numbers.has(row?.number) || row.pull_request) continue;
    if (issues.has(row.number) || !["open", "closed"].includes(row.state)
      || !Array.isArray(row.labels) || !row.labels.some(label => label.name === "fastgentic-redesign")) {
      throw new Error("Invalid tracked issue snapshot");
    }
    issues.set(row.number, row);
  }
  if (issues.size !== numbers.size) throw new Error("Tracked issues are missing");
  return issues;
}

export function tracker(numbers, load = publicIssues, now = () => performance.now()) {
  let refreshAt = -Infinity;
  let current;
  return async function route(method, target) {
    if (method !== "GET") return [405, { error: "read-only tracker" }];
    if (!target.startsWith("/") || target.startsWith("//")) return [404, { error: "unknown route" }];
    const url = new URL(target, "https://localhost");
    if (url.origin !== "https://localhost") return [404, { error: "unknown route" }];
    const detail = url.pathname.startsWith(issuesPath + "/")
      ? url.pathname.slice(issuesPath.length + 1) : "";
    if (url.pathname !== issuesPath && (!/^[1-9]\d*$/.test(detail) || !numbers.has(Number(detail)))) {
      return [404, { error: "unknown tracked issue" }];
    }
    const state = url.searchParams.get("state") ?? "open";
    const page = Number(url.searchParams.get("page") ?? "1");
    const pageSize = Number(url.searchParams.get("per_page") ?? "100");
    if (!["all", "open", "closed"].includes(state) || !Number.isSafeInteger(page) || page < 1
      || !Number.isInteger(pageSize) || pageSize < 1 || pageSize > 100) {
      return [400, { error: "invalid issue query" }];
    }
    if (now() >= refreshAt) {
      refreshAt = now() + refreshMs;
      current = Promise.resolve().then(load).then(rows => issueSnapshot(rows, numbers));
    }
    try {
      const issues = await current;
      if (detail) return [200, issues.get(Number(detail))];
      const ordered = [...issues.values()].sort((a, b) => a.number - b.number);
      const matching = ordered.filter(issue => state === "all" || issue.state === state);
      return [200, matching.slice((page - 1) * pageSize, page * pageSize)];
    } catch {
      return [503, { error: "Public issue snapshot unavailable" }];
    }
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [backlog, cert, key, port] = process.argv.slice(2);
  if (!backlog || !cert || !key || !/^[1-9]\d*$/.test(port ?? "") || Number(port) > 65535) {
    throw new Error("Usage: node public-tracker.mjs BACKLOG TLS_CERT TLS_KEY PORT");
  }
  const reader = tracker(registeredIssues(JSON.parse(readFileSync(backlog))));
  const server = createServer({ cert: readFileSync(cert), key: readFileSync(key) }, async (request, response) => {
    let result;
    try {
      result = await reader(request.method, request.url);
    } catch {
      result = [400, { error: "invalid request" }];
    }
    const [status, body] = result;
    response.writeHead(status, { "Content-Type": "application/json", "Cache-Control": "no-store" });
    response.end(JSON.stringify(body));
  });
  server.listen(Number(port), "127.0.0.1");
}
