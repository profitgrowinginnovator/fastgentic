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
  // These JSON inputs also feed provider and historical recovery tests.
  const migration = any(/^examples\/(?:travel\/history-(?:import|archive)|house-buying\/(?:buyerfunding\/review|clearance|coordinator|knowledge\/review|portfolio|sellerfirm)\/(?:application|records|workspace))\.json$/);
  const rust = full || migration || code.some(file => !(
    /^(?:examples\/[a-z0-9-]+\/|docs\/prototypes\/).+\.json$/.test(file) &&
    !/(?:package|tsconfig|lock|schema)/.test(file)
    || /^sdk\/.+\.(?:tsx?|css)$/.test(file)
  ));
  const audit = full || any(/(?:^|\/)(?:Cargo\.(?:toml|lock)|package(?:-lock)?\.json|\.npmrc|npm-shrinkwrap\.json|quality-security\.yml)$/);
  const planner = full || any(/^(?:scripts\/(?:inventory\/|distribution\/pr[_-]|orchestration\/documentation)|\.github\/workflows\/(?:quality-security|documentation)|scripts\/demos\/catalog\.json)/);
  const rig = full || any(/^(?:spikes\/rig-|crates\/(?:provider-contracts|local-values|value-secrets)\/|src\/operations\/(?:demo|values)|\.github\/workflows\/(?:model-sdk|quality-security))/);
  return { rust, sdk, audit, planner, rig };
}

// PR checks are read-only. Published deliveries still use the full Rust
// selector on main, including shared SDK and distribution inputs.
export function workspaceChecks(files, demos) {
  const ids = new Set();
  for (const demo of demos) {
    if (!demo.verify_restart) continue;
    if (!/^[a-z][a-z0-9-]{0,63}$/.test(demo.id) || ids.has(demo.id))
      throw Error("Invalid workspace check ID");
    if (!files.length || files.some(file => !document(file) && (
        ["scripts/demos/catalog.json", "scripts/demos/check-workspace.mjs"].includes(file) ||
        file.startsWith("sdk/embed/") ||
        demo.delivery_inputs.some(input => file.startsWith(input)))))
      ids.add(demo.id);
  }
  return [...ids].sort();
}

// Reuse the verified PR diff. Shared journey tooling still exercises both
// restart cases. The signed build remains aggregate under the release policy.
export function installedChecks(files, demos) {
  const shared = !files.length || files.some(file => [
    "examples/travel/runtime.mjs", "scripts/demos/webchat-browser.mjs", "scripts/demos/webchat-browser.json",
    "sdk/tests/journal-revocation.mjs", "scripts/demos/catalog.json",
    ".github/workflows/installed-journeys.yml", ".github/workflows/demo-qualify.yml",
    ".github/workflows/demo-build.yml",
  ].includes(file));
  const selected = workspaceChecks(shared ? [] : files, demos);
  const build = shared || selected.length > 0 || files.some(file =>
    !document(file) && (file.startsWith("examples/house-buying-assisted/") ||
    file === "sdk/tests/house-sale-audit.mjs"));
  return { build, selected };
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
  const workspaces = only ? [] : workspaceChecks(files,
    JSON.parse(readFileSync("scripts/demos/catalog.json", "utf8")).demos);
  appendFileSync(process.env.GITHUB_OUTPUT, "workspaces=" + JSON.stringify(workspaces) + "\n");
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
