import { execFileSync } from "node:child_process";
import { appendFileSync, existsSync, readFileSync, lstatSync } from "node:fs";
import { pathToFileURL } from "node:url";

export function document(path) {
  if (!path || /[\x00-\x1f\x7f\\]/.test(path) || path.split("/").some(s => !s || s === "." || s === "..")) return false;
  return /\.md$/.test(path) ||
    /^docs\/.+\.(?:png|webp|jpg|jpeg)$/.test(path);
}

// Unknown inputs take the full path. Limit exclusions to leaf data with no
// build scripts, package manifests, executable tools or native interfaces.
export function checks(files) {
  const code = files.filter(file => !document(file));
  const any = pattern => !files.length || code.some(file => pattern.test(file));
  const known = /^(?:src\/|crates\/|components\/|sdk\/|examples\/|scripts\/|spikes\/|\.github\/|docs\/prototypes\/)/;
  const full = !files.length || code.some(file => !known.test(file) || /[\\\x00-\x1f]/.test(file));
  const sdk = full || any(/^(?:sdk\/|examples\/embedded-|src\/operations\/(?:sdk|demo)|crates\/(?:contracts|provider-contracts)\/|scripts\/pr14\/|\.github\/workflows\/quality-security)/);
  const rust = full || code.some(file => !(
    /^(?:examples\/[a-z0-9-]+\/|docs\/prototypes\/).+\.json$/.test(file) &&
    !/(?:package|tsconfig|lock|schema)/.test(file)
    || /^sdk\/.+\.(?:tsx?|css)$/.test(file)
  ));
  const audit = full || any(/(?:^|\/)(?:Cargo\.(?:toml|lock)|package(?:-lock)?\.json|\.npmrc|npm-shrinkwrap\.json|quality-security\.yml)$/);
  const planner = full || any(/^(?:scripts\/(?:inventory\/|distribution\/pr[_-]|orchestration\/documentation)|\.github\/workflows\/(?:quality-security|documentation)|scripts\/demos\/catalog\.json)/);
  const rig = full || any(/^(?:spikes\/rig-|crates\/(?:provider-contracts|local-values|value-secrets)\/|src\/operations\/(?:demo|values)|\.github\/workflows\/(?:model-sdk|quality-security))/);
  return { rust, sdk, audit, planner, rig };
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
  const plan = checks(files);
  const only = files.length > 0 && files.every(document);
  const docs = files.filter(document).length;
  if (docs || !files.length) {
    execFileSync(process.execPath, ["scripts/orchestration/readme.mjs"], {stdio:"inherit"});
    execFileSync(process.execPath, ["scripts/orchestration/check-constitution.mjs", "--documentation"], {stdio:"inherit"});
  }
  for (const [name, enabled] of Object.entries(plan)) {
    appendFileSync(process.env.GITHUB_OUTPUT, name + "=" + enabled + "\n");
  }
  if (files.length && !plan.rust) {
    for (const path of files.filter(f => !document(f) && f.endsWith(".json"))) {
      if (existsSync(path)) {
        if (!lstatSync(path).isFile()) throw Error("Expected regular JSON input");
        JSON.parse(readFileSync(path, "utf8"));
      }
    }
  }
  appendFileSync(process.env.GITHUB_OUTPUT, "only=" + only + "\n");
  appendFileSync(process.env.GITHUB_STEP_SUMMARY,
    "Changed paths: " + files.length + ". Documentation: " + docs +
    ". " + (only ? "Documentation checks only." : "Selected checks: " + Object.keys(plan).filter(key => plan[key]).join(", ")) + "\n");
}
