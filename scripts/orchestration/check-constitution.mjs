import { execFileSync } from "node:child_process";
import { readFileSync, realpathSync } from "node:fs";
import { dirname, extname, isAbsolute, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const constitution = "AGENTS.md";
const governingDocs = [
  "VISION.md",
  "ARCHITECTURE.md",
  "CONTRACTS.md",
  "HUMAN_WORK.md",
  "IMPLEMENTATION.md",
  "CATALOGUE.md",
  "SECURITY.md",
  "DESIGN.md",
  "ORCHESTRATION.md",
];
const nested = execFileSync("git", ["ls-files", "-z", "--", ":(glob)**/AGENTS.md"], {
  cwd: root,
  encoding: "utf8",
}).split("\0").filter((file) => file && file !== constitution);
const errors = [];

function insideRepository(path) {
  const location = relative(root, path);
  return !isAbsolute(location) && location !== ".." && !location.startsWith(".." + sep);
}

function markdown(file) {
  const source = readFileSync(file, "utf8");
  // Ignore fenced examples. Validate explicit inline links and reference definitions.
  return source.replace(/^ {0,3}(```+|~~~+)[^\n]*\n[\s\S]*?^ {0,3}\1[`~]*[ \t]*$/gm, "");
}

function localLinks(source) {
  const expressions = [
    /\[[^\]]*\]\(\s*(?:<([^>\n]+)>|([^\s)]+))/g,
    /^ {0,3}\[[^\]\n]+\]:[ \t]*(?:<([^>\n]+)>|([^\s]+))/gm,
  ];
  return expressions.flatMap((expression) => [...source.matchAll(expression)])
    .map((match) => match[1] ?? match[2])
    .filter((destination) => !/^(https?:|mailto:|\/\/)/i.test(destination));
}

function headingAnchors(source) {
  const anchors = new Set();
  for (const [, heading] of source.matchAll(/^ {0,3}#{1,6}[ \t]+(.+?)\s*#*\s*$/gm)) {
    const slug = heading.trim().toLowerCase()
      .replace(/[^\p{L}\p{M}\p{N}_ -]/gu, "").replaceAll(" ", "-");
    let anchor = slug;
    for (let suffix = 1; anchors.has(anchor); suffix += 1) {
      anchor = slug + "-" + suffix;
    }
    anchors.add(anchor);
  }
  return anchors;
}

function checkLinks(file, source) {
  const targets = new Set();
  for (const destination of localLinks(source)) {
    try {
      const [path, fragment] = destination.split("#", 2).map(decodeURIComponent);
      const candidate = path ? resolve(root, dirname(file), path) : resolve(root, file);
      if (!insideRepository(candidate)) throw new Error("target leaves the repository");
      const resolved = realpathSync(candidate);
      if (!insideRepository(resolved)) throw new Error("target leaves the repository");
      if (fragment && extname(resolved).toLowerCase() === ".md") {
        if (!headingAnchors(markdown(resolved)).has(fragment)) {
          throw new Error("section does not exist");
        }
      }
      targets.add(relative(root, resolved));
    } catch (error) {
      const reason = error.code === "ENOENT" ? "target does not exist" : error.message;
      errors.push(file + " → " + destination + ": " + reason);
    }
  }
  return targets;
}

const documents = new Set([
  constitution,
  ...governingDocs,
  "docs/adr/0035-constitution-and-declarative-migration.md",
  "docs/operations/architecture-alignment.md",
  ...nested,
]);
if (process.argv.includes("--documentation")) {
  for (const file of execFileSync("git", ["ls-files", "-z", "--", "*.md"], {cwd: root, encoding: "utf8"}).split("\0")) {
    if (file && (!file.includes("/") || file.startsWith("docs/") || file.startsWith("prs/"))) documents.add(file);
  }
}
for (const file of documents) {
  try {
    const path = realpathSync(resolve(root, file));
    if (!insideRepository(path)) throw new Error("document leaves the repository");
    const links = checkLinks(file, markdown(path));
    const required = file === constitution ? governingDocs : nested.includes(file) ? [constitution] : [];
    for (const target of required) {
      if (!links.has(target)) errors.push(file + ": missing a link to " + target);
    }
  } catch (error) {
    errors.push(file + ": " + error.message);
  }
}

if (errors.length) {
  console.error(errors.join("\n"));
  process.exitCode = 1;
} else {
  console.log("Constitution and local links passed for " + documents.size + " documents.");
}
