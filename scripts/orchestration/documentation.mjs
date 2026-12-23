import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

export function document(path) {
  if (!path || /[\x00-\x1f\x7f\\]/.test(path) || path.split("/").some(s => !s || s === "." || s === "..")) return false;
  return /\.md$/.test(path) ||
    /^docs\/.+\.(?:png|webp|jpg|jpeg)$/.test(path);
}

export function changes(base) {
  if (!/^(?:[0-9a-f]{40}|[0-9a-f]{64})$/.test(base)) return [];
  const git = (...args) => execFileSync("git", args, { maxBuffer: 1024 * 1024 });
  try {
    if (git("rev-parse", "--verify", base + "^{commit}").toString().trim() !== base) return [];
    git("merge-base", "--is-ancestor", base, "HEAD");
    const raw = git("diff", "--no-renames", "--no-ext-diff", "--ignore-submodules=none", "--name-only", "-z", base, "HEAD", "--");
    const text = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(raw);
    return text.endsWith("\0") ? text.slice(0, -1).split("\0") : [];
  } catch {
    console.warn("Incomplete history or invalid diff. Selecting code checks.");
    return [];
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const files = changes(process.env.BASE);
  const only = files.length > 0 && files.every(document);
  const docs = files.filter(document).length;
  if (docs || !files.length) {
    execFileSync(process.execPath, ["scripts/orchestration/readme.mjs"], {stdio:"inherit"});
    execFileSync(process.execPath, ["scripts/orchestration/check-constitution.mjs", "--documentation"], {stdio:"inherit"});
  }
  appendFileSync(process.env.GITHUB_OUTPUT, "only=" + only + "\n");
  appendFileSync(process.env.GITHUB_STEP_SUMMARY,
    "Changed paths: " + files.length + ". Documentation: " + docs +
    ". " + (only ? "Documentation checks only." : "Code checks enabled.") + "\n");
}
